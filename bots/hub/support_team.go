package main

import (
	"context"
	"errors"
	"html"
	"strconv"
	"strings"
	"unicode/utf16"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// Группа команды: топик на каждого человека, карточка с кнопками, ответы (docs/support.md).

const (
	reactionDelivered = "👍"  // ответ дошёл
	supportLang       = "ru" // язык карточки и служебных сообщений
	maxTopicName      = 128  // предел Telegram
)

// ---------- топик и карточка ----------

// newTopic заводит человеку топик: в нём сразу карточка, закреплённая, чтобы кнопки были под рукой и в длинной переписке.
func (h *Hub) newTopic(ctx context.Context, from *models.User, person apiclient.SupportPerson) (int, error) {
	chat := h.cfg.SupportChatID
	topic, err := h.tg.CreateForumTopic(ctx, &bot.CreateForumTopicParams{ChatID: chat, Name: topicName(from)})
	if err != nil {
		return 0, err
	}
	id := topic.MessageThreadID
	if err := h.api.SupportPutTopic(ctx, int64(id)); err != nil {
		return 0, err
	}
	card, err := h.tg.SendMessage(ctx, &bot.SendMessageParams{
		ChatID: chat, MessageThreadID: id, Text: personCard(from, person), ParseMode: models.ParseModeHTML,
		DisableNotification: true, ReplyMarkup: topicKeys(id, false),
	})
	if err != nil { // переписка важнее карточки
		h.log.Error("support card", "topic", id, "err", err)
		return id, nil
	}
	if _, err := h.tg.PinChatMessage(ctx, &bot.PinChatMessageParams{ChatID: chat, MessageID: card.ID, DisableNotification: true}); err != nil {
		h.log.Debug("support card is not pinned", "topic", id, "err", err)
	}
	return id, nil
}

func personName(u *models.User) string {
	if name := botmw.DisplayName(u); name != "" {
		return name
	}
	return "id " + strconv.FormatInt(u.ID, 10)
}

func topicName(u *models.User) string {
	name := personName(u)
	if u.Username != "" {
		name += " · @" + u.Username
	}
	if r := []rune(name); len(r) > maxTopicName {
		name = string(r[:maxTopicName])
	}
	return name
}

func personCard(u *models.User, p apiclient.SupportPerson) string {
	username := ""
	if u.Username != "" {
		username = "@" + u.Username + " · "
	}
	return i18n.T(supportLang, "hub.support_card",
		"name", html.EscapeString(personName(u)), "username", username, "id", u.ID,
		"since", i18n.Date(supportLang, p.Since), "plan", html.EscapeString(p.PlanName), "anime", p.Anime, "manga", p.Manga)
}

// topicKeys — кнопки карточки. Они несут решение («отметить», «вернуть»), поэтому повторное нажатие ничего не портит.
func topicKeys(topic int, spam bool) *models.InlineKeyboardMarkup {
	key := func(text string, status apiclient.SupportStatus) Button {
		return btn(i18n.T(supportLang, text), actThread, string(status), strconv.Itoa(topic))
	}
	buttons := row(key("hub.btn_support_close", apiclient.SupportStatusClosed), key("hub.btn_support_spam", apiclient.SupportStatusSpam))
	if spam {
		buttons = row(key("hub.btn_support_unspam", apiclient.SupportStatusOpen))
	}
	return View{Rows: [][]Button{buttons}}.Markup()
}

// openTopic и closeTopic не сообщают о неудаче наверх: топик уже может быть в нужном состоянии, а писать в закрытый боту можно.
func (h *Hub) openTopic(ctx context.Context, topic int) {
	if _, err := h.tg.ReopenForumTopic(ctx, &bot.ReopenForumTopicParams{ChatID: h.cfg.SupportChatID, MessageThreadID: topic}); err != nil {
		h.log.Debug("support topic is not reopened", "topic", topic, "err", err)
	}
}

func (h *Hub) closeTopic(ctx context.Context, topic int) {
	if _, err := h.tg.CloseForumTopic(ctx, &bot.CloseForumTopicParams{ChatID: h.cfg.SupportChatID, MessageThreadID: topic}); err != nil {
		h.log.Debug("support topic is not closed", "topic", topic, "err", err)
	}
}

// ---------- апдейты группы ----------

func (h *Hub) onSupportChat(ctx context.Context, u *models.Update) {
	switch {
	case u.CallbackQuery != nil:
		h.onTopicButton(ctx, u.CallbackQuery)
	case u.Message != nil && u.Message.ForumTopicClosed != nil: // закрыли средствами Telegram, а не кнопкой
		err := h.api.SupportPutStatus(ctx, int64(u.Message.MessageThreadID), apiclient.SupportStatusClosed)
		if err != nil && !apiclient.IsCode(err, "not_found") {
			h.log.Error("support status", "err", err)
		}
	case u.Message != nil:
		h.onTeamMessage(ctx, u.Message)
	}
}

// onTeamMessage передаёт человеку всё, что команда написала в его топике, и реплаи на его сообщения из общего чата: у них топик тот же.
// Не уходят заметки `//`, команды и сообщения вне топиков людей.
func (h *Hub) onTeamMessage(ctx context.Context, m *models.Message) {
	topic, reply := 0, 0
	if m.IsTopicMessage {
		topic = m.MessageThreadID
	}
	if m.ReplyToMessage != nil {
		reply = m.ReplyToMessage.ID
	}
	if (topic == 0 && reply == 0) || !copyable(m) || strings.HasPrefix(m.Text+m.Caption, "/") {
		return
	}
	to, err := h.api.SupportRecipient(ctx, int64(topic), int64(reply))
	if apiclient.IsCode(err, "not_found") {
		return
	}
	if err == nil {
		err = h.answerPerson(ctx, m, to)
	}
	if err == nil {
		h.react(ctx, m.Chat.ID, m.ID, reactionDelivered)
		return
	}
	key := "hub.support_retry"
	if errors.Is(err, bot.ErrorForbidden) {
		key = "hub.support_undelivered"
	}
	h.log.Error("support answer", "message_id", m.ID, "err", err)
	if _, err := h.tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: m.Chat.ID, MessageThreadID: topic, Text: i18n.T(supportLang, key), ReplyParameters: replyTo(m.ID)}); err != nil {
		h.log.Error("support note", "err", err)
	}
}

func replyTo(id int) *models.ReplyParameters {
	if id == 0 {
		return nil
	}
	return &models.ReplyParameters{MessageID: id, AllowSendingWithoutReply: true}
}

// Пределы Telegram: текст сообщения и подпись к файлу.
const (
	maxMessageText = 4096
	maxCaption     = 1024
)

// signed ставит над ответом команды заголовок «Ответ поддержки», чтобы было видно, кто пишет. Оформление самого ответа сдвигается вместе с текстом.
// ok = false — вместе с заголовком не помещается.
func signed(lang, text string, entities []models.MessageEntity, limit int) (string, []models.MessageEntity, bool) {
	head := i18n.T(lang, "hub.support_answer")
	size := func(s string) int { return len(utf16.Encode([]rune(s))) } // смещения Telegram считает в UTF-16
	out := []models.MessageEntity{{Type: models.MessageEntityTypeBold, Offset: 0, Length: size(head)}}
	if text == "" {
		return head, out, true
	}
	head += "\n\n"
	for _, e := range entities {
		e.Offset += size(head)
		out = append(out, e)
	}
	return head + text, out, size(head+text) <= limit
}

// captioned — вложение, у которого бывает подпись.
func captioned(m *models.Message) bool {
	return len(m.Photo) > 0 || m.Video != nil || m.Document != nil || m.Voice != nil || m.Audio != nil || m.Animation != nil
}

func (h *Hub) answerPerson(ctx context.Context, m *models.Message, to *apiclient.SupportRecipient) error {
	lang := i18n.Lang(to.Language)
	keys := View{Rows: [][]Button{row(btn(i18n.T(lang, "hub.btn_support_reply"), actSupport, "r"))}}.Markup()
	quote := replyTo(int(ptr(to.UserMessageId)))
	send := func(text string, entities []models.MessageEntity, keys models.ReplyMarkup) error {
		_, err := h.tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: to.TelegramId, Text: text, Entities: entities, ReplyParameters: quote, ReplyMarkup: keys})
		return err
	}
	media := &bot.CopyMessageParams{ChatID: to.TelegramId, FromChatID: m.Chat.ID, MessageID: m.ID, ReplyMarkup: keys}
	var err error
	if text, entities, ok := signed(lang, m.Text, m.Entities, maxMessageText); m.Text != "" && ok {
		err = send(text, entities, keys)
	} else if text, entities, ok := signed(lang, m.Caption, m.CaptionEntities, maxCaption); captioned(m) && ok {
		media.Caption, media.CaptionEntities, media.ReplyParameters = text, entities, quote
		_, err = h.tg.CopyMessage(ctx, media)
	} else { // стикер, кружок или слишком длинный ответ: заголовок отдельным сообщением
		head, bold, _ := signed(lang, "", nil, maxMessageText)
		if err = send(head, bold, nil); err == nil {
			_, err = h.tg.CopyMessage(ctx, media)
		}
	}
	if err != nil {
		return err
	}
	// человек может ответить обычным сообщением, кнопка не обязательна
	if err := h.state.Set(ctx, to.TelegramId, stateSupport, supportTTL); err != nil {
		h.log.Warn("support state", "err", err)
	}
	return nil
}

// onTopicButton — кнопки карточки: закрыть разговор, отметить спам, вернуть человека.
func (h *Hub) onTopicButton(ctx context.Context, q *models.CallbackQuery) {
	cb, ok := parseCallback(q.Data)
	value, id, _ := strings.Cut(cb.Arg(0), ":")
	topic, err := strconv.Atoi(id)
	status := apiclient.SupportStatus(value)
	if !ok || cb.Action != actThread || err != nil || !status.Valid() {
		h.answer(ctx, q.ID, "")
		return
	}
	if err := h.api.SupportPutStatus(ctx, int64(topic), status); err != nil {
		h.log.Error("support status", "topic", topic, "err", err)
		h.answer(ctx, q.ID, i18n.T(supportLang, "hub.err_generic"))
		return
	}
	switch status {
	case apiclient.SupportStatusClosed:
		h.closeTopic(ctx, topic)
		h.answer(ctx, q.ID, i18n.T(supportLang, "hub.support_closed"))
	case apiclient.SupportStatusSpam:
		h.swapKeys(ctx, q, topicKeys(topic, true))
		h.closeTopic(ctx, topic)
		h.answer(ctx, q.ID, i18n.T(supportLang, "hub.support_spammed"))
	case apiclient.SupportStatusOpen:
		h.openTopic(ctx, topic)
		h.swapKeys(ctx, q, topicKeys(topic, false))
		h.answer(ctx, q.ID, i18n.T(supportLang, "hub.support_unspammed"))
	}
}

func (h *Hub) swapKeys(ctx context.Context, q *models.CallbackQuery, keys *models.InlineKeyboardMarkup) {
	id := 0
	switch {
	case q.Message.Message != nil:
		id = q.Message.Message.ID
	case q.Message.InaccessibleMessage != nil:
		id = q.Message.InaccessibleMessage.MessageID
	}
	if _, err := h.tg.EditMessageReplyMarkup(ctx, &bot.EditMessageReplyMarkupParams{ChatID: h.cfg.SupportChatID, MessageID: id, ReplyMarkup: keys}); err != nil {
		h.log.Warn("support card buttons", "err", err)
	}
}
