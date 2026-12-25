package main

import (
	"context"
	"errors"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// Поддержка (docs/support.md). Человек пишет в личку, бот копирует сообщения в закрытый канал команды; ответ на пост канала бот копирует
// человеку. Номера обращений, лимит и связь «пост → человек» хранит API, текст переписки остаётся только в Telegram.

// startSupport — `/start support`: ссылка с сайта открывает хаб сразу на вводе вопроса.
const startSupport = "support"

// supportTTL — сколько после вопроса или ответа команды обычные сообщения уходят в поддержку.
const supportTTL = 24 * time.Hour

const (
	reactionSent      = "👌"  // человеку: сообщение добавлено к обращению
	reactionDelivered = "👍"  // команде: ответ дошёл
	supportLang       = "ru" // язык служебных сообщений канала
)

type supportDesk struct {
	// off — канал открыт для всех: переписку в него отправлять нельзя.
	off atomic.Bool
	// sending не даёт сообщениям одного человека (альбому) завести две шапки.
	sending [32]sync.Mutex
}

func (h *Hub) supportOn() bool { return h.cfg.SupportChatID != 0 && !h.support.off.Load() }

// checkSupportChat на старте проверяет, что канал доступен боту и закрыт от посторонних.
func (h *Hub) checkSupportChat(ctx context.Context) {
	if h.cfg.SupportChatID == 0 {
		return
	}
	chat, err := h.tg.GetChat(ctx, &bot.GetChatParams{ChatID: h.cfg.SupportChatID})
	switch {
	case err != nil:
		h.log.Error("support chat is not available: add the bot as an administrator", "err", err)
	case chat.Username != "":
		h.support.off.Store(true)
		h.log.Error("support is off: the chat is public, make it private", "username", chat.Username)
	}
}

// ---------- личка ----------

// askSupport просит описать вопрос. Поддержка через бота не настроена — показываем, куда писать по оплате.
func (h *Hub) askSupport(ctx context.Context, s *botmw.Session, msgID int, state string) {
	if !h.supportOn() {
		h.show(ctx, s, msgID, simpleView(h.paySupportText(s.Lang), toMenu(s.Lang)))
		return
	}
	if err := h.state.Set(ctx, s.TelegramID, state, supportTTL); err != nil {
		h.fail(ctx, s, msgID, "hub.err_generic", err)
		return
	}
	h.show(ctx, s, msgID, supportPrompt(s.Lang, state))
}

func supportPrompt(lang, state string) View {
	key := "hub.support_prompt"
	if state == stateSupportPay {
		key = "hub.support_prompt_pay"
	}
	return simpleView(i18n.T(lang, key), toMenu(lang))
}

func (h *Hub) supportAction(ctx context.Context, s *botmw.Session, q *models.CallbackQuery, msgID int, arg string) {
	if arg == "" || !h.supportOn() {
		h.askSupport(ctx, s, msgID, stateSupport)
		return
	}
	if arg == "r" { // кнопка стоит под ответом команды: его не правим, приглашение приходит ниже
		if err := h.state.Set(ctx, s.TelegramID, stateSupport, supportTTL); err != nil {
			h.log.Error("support state", "request_id", s.RequestID, "err", err)
		}
		h.notify(ctx, s.ChatID, supportPrompt(s.Lang, stateSupport))
		return
	}
	if id, err := strconv.Atoi(arg); err == nil && id > 0 {
		h.sendToSupport(ctx, s, &q.From, id, stateSupport)
	}
}

// copyable — сообщение с содержимым, которое Telegram разрешает копировать (служебные «закреплено», «вступил» сюда не входят).
func copyable(m *models.Message) bool {
	return m.Text != "" || len(m.Photo) > 0 || m.Video != nil || m.Document != nil || m.Voice != nil || m.Audio != nil ||
		m.VideoNote != nil || m.Animation != nil || m.Sticker != nil || m.Contact != nil || m.Location != nil
}

// onSupportMessage забирает обычное сообщение: в разговоре с поддержкой отправляет его, вне разговора предлагает отправить.
// Такие сообщения бот не удаляет: это переписка. false — сообщение не для поддержки.
func (h *Hub) onSupportMessage(ctx context.Context, s *botmw.Session, m *models.Message) bool {
	if !h.supportOn() || !copyable(m) {
		return false
	}
	switch state, _ := h.state.Get(ctx, s.TelegramID); state {
	case stateSupport, stateSupportPay:
		h.sendToSupport(ctx, s, m.From, m.ID, state)
	case "":
		h.notify(ctx, s.ChatID, View{Text: i18n.T(s.Lang, "hub.support_offer"), Rows: [][]Button{
			row(btn(i18n.T(s.Lang, "hub.btn_support_send"), actSupport, strconv.Itoa(m.ID))), toMenu(s.Lang),
		}})
	default:
		return false
	}
	return true
}

func (h *Hub) sendToSupport(ctx context.Context, s *botmw.Session, from *models.User, msgID int, state string) {
	lock := &h.support.sending[uint64(s.TelegramID)%uint64(len(h.support.sending))]
	lock.Lock()
	defer lock.Unlock()

	ticket, first, err := h.relay(ctx, s, from, msgID, state)
	switch {
	case apiclient.IsCode(err, "rate_limited"):
		h.notify(ctx, s.ChatID, simpleView(i18n.T(s.Lang, "hub.support_many"), toMenu(s.Lang)))
		return
	case err != nil:
		h.log.Error("support relay", "request_id", s.RequestID, "err", err)
		h.notify(ctx, s.ChatID, simpleView(i18n.T(s.Lang, "hub.support_failed"), toMenu(s.Lang)))
		return
	case first:
		h.notify(ctx, s.ChatID, simpleView(i18n.T(s.Lang, "hub.support_sent", "id", ticket), toMenu(s.Lang)))
	default:
		h.react(ctx, s.ChatID, msgID, reactionSent)
	}
	if err := h.state.Set(ctx, s.TelegramID, state, supportTTL); err != nil {
		h.log.Warn("support state", "request_id", s.RequestID, "err", err)
	}
}

// relay копирует сообщение в канал под шапку обращения; первая копия обращения сначала публикует шапку.
func (h *Hub) relay(ctx context.Context, s *botmw.Session, from *models.User, msgID int, state string) (ticket int64, first bool, err error) {
	topic := apiclient.General
	if state == stateSupportPay {
		topic = apiclient.Payment
	}
	t, err := h.api.SupportOpen(ctx, topic)
	if err != nil {
		return 0, false, err
	}
	head := int(ptr(t.HeadMessageId))
	if first = head == 0; first {
		m, err := h.tg.SendMessage(ctx, supportHead(h.cfg.SupportChatID, t.Id, from, topic))
		if err != nil {
			return t.Id, true, err
		}
		head = m.ID
		if err := h.api.SupportAddPost(ctx, t.Id, int64(head), 0); err != nil {
			return t.Id, true, err
		}
	}
	c, err := h.tg.CopyMessage(ctx, &bot.CopyMessageParams{
		ChatID: h.cfg.SupportChatID, FromChatID: s.ChatID, MessageID: msgID, DisableNotification: first, ReplyParameters: replyTo(head),
	})
	if err != nil {
		return t.Id, first, err
	}
	// Сообщение уже у команды: просить человека повторить нельзя. Ответить можно и на шапку.
	if err := h.api.SupportAddPost(ctx, t.Id, int64(c.ID), int64(msgID)); err != nil {
		h.log.Error("support post is not linked", "ticket", t.Id, "message_id", c.ID, "err", err)
	}
	return t.Id, first, nil
}

func supportHead(chat, ticket int64, from *models.User, topic apiclient.SupportTopic) *bot.SendMessageParams {
	who := make([]string, 0, 3)
	if name := botmw.DisplayName(from); name != "" {
		who = append(who, name)
	}
	if from.Username != "" {
		who = append(who, "@"+from.Username)
	}
	who = append(who, "id "+strconv.FormatInt(from.ID, 10))
	about := ""
	if topic == apiclient.Payment {
		about = i18n.T(supportLang, "hub.support_head_pay")
	}
	v := View{Rows: [][]Button{row(btn(i18n.T(supportLang, "hub.btn_support_close"), actClose, strconv.FormatInt(ticket, 10)))}}
	return &bot.SendMessageParams{
		ChatID: chat, Text: i18n.T(supportLang, "hub.support_head", "id", ticket, "topic", about, "who", strings.Join(who, ", ")), ReplyMarkup: v.Markup(),
	}
}

func replyTo(id int) *models.ReplyParameters {
	if id == 0 {
		return nil
	}
	return &models.ReplyParameters{MessageID: id, AllowSendingWithoutReply: true}
}

// react — тихий ответ «принято». Реакции в чате могут быть выключены, это не ошибка.
func (h *Hub) react(ctx context.Context, chat int64, msgID int, emoji string) {
	if _, err := h.tg.SetMessageReaction(ctx, &bot.SetMessageReactionParams{ChatID: chat, MessageID: msgID, Reaction: []models.ReactionType{{
		Type:              models.ReactionTypeTypeEmoji,
		ReactionTypeEmoji: &models.ReactionTypeEmoji{Type: models.ReactionTypeTypeEmoji, Emoji: emoji},
	}}}); err != nil {
		h.log.Debug("support reaction", "err", err)
	}
}

// ---------- канал команды ----------

func (h *Hub) onSupportChat(ctx context.Context, u *models.Update) {
	switch {
	case u.ChannelPost != nil:
		h.onSupportReply(ctx, u.ChannelPost)
	case u.Message != nil:
		h.onSupportReply(ctx, u.Message)
	case u.CallbackQuery != nil:
		h.onSupportClose(ctx, u.CallbackQuery)
	}
}

// onSupportReply передаёт человеку ответ на пост обращения. Остальное в канале (заметки, ответы друг другу) человеку не уходит.
func (h *Hub) onSupportReply(ctx context.Context, m *models.Message) {
	if m.ReplyToMessage == nil || !copyable(m) {
		return
	}
	to, err := h.api.SupportRecipient(ctx, int64(m.ReplyToMessage.ID))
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
	if _, err := h.tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: m.Chat.ID, Text: i18n.T(supportLang, key), ReplyParameters: replyTo(m.ID)}); err != nil {
		h.log.Error("support note", "err", err)
	}
}

func (h *Hub) answerPerson(ctx context.Context, m *models.Message, to *apiclient.SupportRecipient) error {
	v := View{Rows: [][]Button{row(btn(i18n.T(i18n.Lang(to.Language), "hub.btn_support_reply"), actSupport, "r"))}}
	if _, err := h.tg.CopyMessage(ctx, &bot.CopyMessageParams{
		ChatID: to.TelegramId, FromChatID: m.Chat.ID, MessageID: m.ID, ReplyParameters: replyTo(int(ptr(to.UserMessageId))), ReplyMarkup: v.Markup(),
	}); err != nil {
		return err
	}
	// человек может ответить обычным сообщением, кнопка не обязательна
	if err := h.state.Set(ctx, to.TelegramId, stateSupport, supportTTL); err != nil {
		h.log.Warn("support state", "err", err)
	}
	return nil
}

func (h *Hub) onSupportClose(ctx context.Context, q *models.CallbackQuery) {
	cb, ok := parseCallback(q.Data)
	id, err := strconv.ParseInt(cb.Arg(0), 10, 64)
	if !ok || cb.Action != actClose || err != nil {
		h.answer(ctx, q.ID, "")
		return
	}
	if err := h.api.SupportClose(ctx, id); err != nil {
		h.log.Error("support close", "ticket", id, "err", err)
		h.answer(ctx, q.ID, i18n.T(supportLang, "hub.err_generic"))
		return
	}
	closed := i18n.T(supportLang, "hub.support_closed")
	if m := q.Message.Message; m != nil {
		if _, err := h.tg.EditMessageText(ctx, &bot.EditMessageTextParams{ChatID: m.Chat.ID, MessageID: m.ID, Text: m.Text + "\n\n" + closed}); err != nil {
			h.log.Warn("support head", "ticket", id, "err", err)
		}
	}
	h.answer(ctx, q.ID, closed)
}
