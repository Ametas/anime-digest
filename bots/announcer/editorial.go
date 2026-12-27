package main

import (
	"context"
	"encoding/base64"
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"
	"unicode/utf8"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/ametas/anime-digest/libs/go/config"
	"github.com/ametas/anime-digest/libs/go/forum"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"
)

func (d digestTransport) attachEditorial(app *botrun.App, client func() *bot.Bot) {
	options := app.Options
	app.Options = func(extra ...bot.Option) []bot.Option {
		return options(append(extra, bot.WithCallbackQueryDataHandler("ed:", bot.MatchTypePrefix, d.editorialButton),
			bot.WithCallbackQueryDataHandler("et:", bot.MatchTypePrefix, d.topicButton),
			bot.WithMessageTextHandler("", bot.MatchTypePrefix, d.editorialNote))...)
	}
	app.Extra = append(app.Extra, botrun.Consumer{
		Stream: config.Get("EDITORIAL_EVENTS_STREAM", "events.editorial"), Broadcast: true,
		Handler: func(ctx context.Context, ev redisconsumer.Event) error {
			switch ev.Fields["topic"] {
			case "editorial.ready":
				return d.drainEditorial(ctx, client())
			case "editorial.notice":
				return d.editorialNotice(ctx, client(), ev.Fields["data"])
			case "editorial.pin":
				d.pinPreview(ctx, client(), ev.Fields["data"])
			case "editorial.topic":
				return d.proposeTopic(ctx, client(), ev.Fields["data"])
			case "editorial.remove":
				for _, c := range d.each() {
					if c.channel == 0 {
						continue
					}
					if err := c.syncChannel(ctx, client()); err != nil {
						return err
					}
				}
				return nil
			case "editorial.poll":
				return d.closePoll(ctx, client(), ev.Fields["data"])
			}
			return nil
		},
	})
	app.Background = append(app.Background, func(ctx context.Context, tg *bot.Bot) {
		if err := d.drainEditorial(ctx, tg); err != nil {
			d.log.Error("editorial startup", "err", err)
		}
	})
}

func (d digestTransport) drainEditorial(ctx context.Context, tg *bot.Bot) error {
	for _, c := range d.each() {
		if err := c.drainRubrics(ctx, tg); err != nil {
			return err
		}
	}
	return nil
}

func (d digestTransport) drainRubrics(ctx context.Context, tg *bot.Bot) error {
	for ctx.Err() == nil {
		r, err := d.api.EditorialExchange(ctx, apiclient.EditorialRequest{Action: "poll", Channel: d.channel})
		if err != nil {
			return err
		}
		if r.Task == nil {
			return nil
		}
		task := *r.Task
		id, poll, err := d.sendEditorial(ctx, tg, task)
		refused := false
		if err != nil {
			refused = notDelivered(err)
			d.log.Error("editorial delivery", "id", task.Id, "revision", task.Revision, "state", task.State, "refused", refused, "err", err)
			id = 0
		}
		ack, err := d.api.EditorialExchange(ctx, apiclient.EditorialRequest{Action: string(task.State), Channel: d.channel, Id: task.Id, Revision: task.Revision, MessageId: int32(id), Refused: &refused, PollId: &poll})
		if err != nil {
			return err
		}
		if !ack.Accepted {
			return errors.New("editorial acknowledgement rejected")
		}
	}
	return ctx.Err()
}

func decisionButton(title, action string, id int64, rev int32) models.InlineKeyboardButton {
	return models.InlineKeyboardButton{Text: title, CallbackData: fmt.Sprintf("ed:%s:%d:%d", action, id, rev)}
}

// Кнопки превью. extra — необязательные действия рубрики, их присылает API.
func controls(id int64, rev int32, approved bool, extra []string) models.InlineKeyboardMarkup {
	btn := func(title, action string) models.InlineKeyboardButton { return decisionButton(title, action, id, rev) }
	top := []models.InlineKeyboardButton{btn("Опубликовать сейчас", "publish")}
	if !approved {
		top = append(top, btn("По расписанию", "approve"))
	}
	middle := []models.InlineKeyboardButton{btn("Сменить автора", "author")}
	last := []models.InlineKeyboardButton{btn("Отклонить", "reject")}
	if slices.Contains(extra, "rewrite") {
		middle = append([]models.InlineKeyboardButton{btn("Переписать", "rewrite")}, middle...)
	}
	if slices.Contains(extra, "reselect") {
		last = append([]models.InlineKeyboardButton{btn("Другие тайтлы", "reselect")}, last...)
	}
	rows := [][]models.InlineKeyboardButton{top, middle}
	if slices.Contains(extra, "reframe") {
		rows = append(rows, []models.InlineKeyboardButton{btn("Другие кадры", "reframe")})
	}
	return models.InlineKeyboardMarkup{InlineKeyboard: append(rows, last)}
}

// Есть ли в клавиатуре сообщения кнопка действия.
func hasAction(kb *models.InlineKeyboardMarkup, action string) (string, bool) {
	if kb == nil {
		return "", false
	}
	for _, row := range kb.InlineKeyboard {
		for _, button := range row {
			if strings.HasPrefix(button.CallbackData, "ed:"+action+":") {
				return button.CallbackData, true
			}
		}
	}
	return "", false
}

// Сообщение не ушло: ошибка до обращения к Telegram за отправкой.
var errNotSent = errors.New("editorial message was not sent")

// Точно ли сообщения нет в чате. Обрыв связи и ответы 5xx такой уверенности не дают.
func notDelivered(err error) bool {
	for _, known := range []error{errNotSent, bot.ErrorBadRequest, bot.ErrorForbidden, bot.ErrorUnauthorized, bot.ErrorNotFound, bot.ErrorConflict} {
		if errors.Is(err, known) {
			return true
		}
	}
	return bot.IsTooManyRequestsError(err) || bot.IsMigrateError(err)
}

// Тема модерации рубрики. Ключ прежний: бот продолжает писать в уже созданные темы.
func (d digestTransport) editorialTopic(ctx context.Context, tg *bot.Bot, rubric, name string, state apiclient.EditorialState) (int, string, error) {
	title := "Редакция · " + name
	if state == apiclient.EditorialStateTesting {
		title = "Тесты · " + name
	}
	key := fmt.Sprintf("announcer:topic:%d:%s:%s", d.chat, rubric, state)
	thread, err := d.topic(ctx, tg, key, title)
	return thread, key, err
}

// Удалённую вручную тему создаём заново при следующей попытке.
func (d digestTransport) forgetTopic(ctx context.Context, key string, err error) {
	if key != "" && forum.Gone(err) {
		d.cache.Del(ctx, key)
	}
}

// Адрес сообщения: канал для публикации, тема чата модерации для теста и превью.
func (d digestTransport) editorialParams(ctx context.Context, tg *bot.Bot, t apiclient.EditorialTask) (*bot.SendRichMessageParams, string, error) {
	data, err := base64.StdEncoding.DecodeString(t.CoverBase64)
	if err != nil || len(data) == 0 || t.Markdown == "" {
		return nil, "", errors.New("invalid editorial content")
	}
	slides := make([][]byte, len(t.SlidesBase64))
	for i, s := range t.SlidesBase64 {
		if slides[i], err = base64.StdEncoding.DecodeString(s); err != nil {
			return nil, "", errors.New("invalid editorial slide")
		}
	}
	params := &bot.SendRichMessageParams{RichMessage: richPost(t.Markdown, data, slides...)}
	switch t.State {
	case apiclient.EditorialStatePublishing:
		if d.channel >= 0 || d.channel == d.chat {
			return nil, "", errors.New("missing editorial channel")
		}
		params.ChatID = d.channel
		if t.ReplyTo != nil {
			params.ReplyParameters = &models.ReplyParameters{MessageID: int(*t.ReplyTo), AllowSendingWithoutReply: true}
		}
		return params, "", nil
	case apiclient.EditorialStateTesting, apiclient.EditorialStateReviewing:
		if t.Rubric == "" || strings.TrimSpace(t.Topic) == "" {
			return nil, "", errors.New("missing editorial topic")
		}
		thread, key, err := d.editorialTopic(ctx, tg, string(t.Rubric), t.Topic, t.State)
		if err != nil {
			return nil, "", err
		}
		params.ChatID = d.chat
		params.MessageThreadID = thread
		if t.State == apiclient.EditorialStateReviewing {
			params.ReplyMarkup = controls(t.Id, t.Revision, t.Auto, t.Actions)
		} else if slices.Contains(t.Actions, "reframe") {
			// у теста решать нечего, но кадры карусели сменить можно
			params.ReplyMarkup = models.InlineKeyboardMarkup{InlineKeyboard: [][]models.InlineKeyboardButton{{decisionButton("Другие кадры", "reframe", t.Id, t.Revision)}}}
		}
		return params, key, nil
	default:
		return nil, "", errors.New("unknown editorial state")
	}
}

// Возвращает id поста и опроса (0 — опроса нет или он не ушёл).
func (d digestTransport) sendEditorial(ctx context.Context, tg *bot.Bot, t apiclient.EditorialTask) (int, int32, error) {
	params, key, err := d.editorialParams(ctx, tg, t)
	if err != nil {
		return 0, 0, fmt.Errorf("%w: %w", errNotSent, err)
	}
	msg, err := tg.SendRichMessage(ctx, params)
	if err != nil {
		d.forgetTopic(ctx, key, err)
		return 0, 0, err
	}
	if msg == nil || msg.ID <= 0 {
		return 0, 0, errors.New("missing editorial message id")
	}
	// Канал цитат не видит, даже если API пришлёт их по ошибке.
	if t.Evidence != nil && t.State != apiclient.EditorialStatePublishing {
		d.sendEvidence(ctx, tg, params, msg.ID, *t.Evidence)
	}
	if t.Poll == nil {
		return msg.ID, 0, nil
	}
	return msg.ID, d.sendPoll(ctx, tg, params, msg.ID, *t.Poll), nil
}

func parseEditorial(data string) (apiclient.EditorialRequest, bool) {
	var r apiclient.EditorialRequest
	parts := strings.Split(data, ":")
	if len(parts) != 4 || parts[0] != "ed" {
		return r, false
	}
	switch parts[1] {
	case "approve", "publish", "rewrite", "author", "reselect", "reframe", "reject":
		r.Action = parts[1]
	default:
		return r, false
	}
	id, e1 := strconv.ParseInt(parts[2], 10, 64)
	rev, e2 := strconv.ParseInt(parts[3], 10, 32)
	if e1 != nil || e2 != nil || id <= 0 || rev <= 0 {
		return r, false
	}
	r.Id = id
	r.Revision = int32(rev)
	return r, true
}

// Сообщение этого бота в чате модерации, не пересланное.
func (d digestTransport) ownMessage(tg *bot.Bot, m *models.Message) bool {
	return m != nil && m.Chat.ID == d.chat && m.ID > 0 && m.ForwardOrigin == nil &&
		m.From != nil && m.From.IsBot && tg.ID() > 0 && m.From.ID == tg.ID()
}

// Решения принимают владелец и администраторы чата модерации.
func (d digestTransport) isModerator(ctx context.Context, tg *bot.Bot, user *models.User) bool {
	if user.IsBot || user.ID <= 0 {
		return false
	}
	member, err := tg.GetChatMember(ctx, &bot.GetChatMemberParams{ChatID: d.chat, UserID: user.ID})
	return err == nil && member != nil && (member.Type == models.ChatMemberTypeOwner || member.Type == models.ChatMemberTypeAdministrator)
}

// Передаёт решение в API. Чей это выпуск, по кнопке не видно, но номер у него один на оба канала: чужой канал API не примет.
func (d digestTransport) decide(ctx context.Context, r apiclient.EditorialRequest) bool {
	for _, c := range d.each() {
		r.Channel = c.channel
		if result, err := d.api.EditorialExchange(ctx, r); err == nil && result.Accepted {
			return true
		}
	}
	return false
}

// Сопоставляем кнопку с сообщением своего бота. API дополнительно проверяет
// привязку message_id к версии, поэтому старую клавиатуру нельзя переиспользовать.
func (d digestTransport) moderateEditorial(ctx context.Context, tg *bot.Bot, m *models.Message, user *models.User, data, note string) string {
	const stale = "Выпуск недоступен или уже изменён"
	r, valid := parseEditorial(data)
	if !valid || user == nil || !d.ownMessage(tg, m) {
		return stale
	}
	if !d.isModerator(ctx, tg, user) {
		return "Нужны права администратора чата"
	}
	r.Actor = user.ID
	r.MessageId = int32(m.ID)
	r.Note = note
	if !d.decide(ctx, r) {
		return stale
	}
	edit := &bot.EditMessageReplyMarkupParams{ChatID: d.chat, MessageID: m.ID}
	if r.Action == "approve" {
		var extra []string
		for _, action := range []string{"rewrite", "reselect", "reframe"} {
			if _, ok := hasAction(m.ReplyMarkup, action); ok {
				extra = append(extra, action)
			}
		}
		edit.ReplyMarkup = controls(r.Id, r.Revision, true, extra)
	}
	_, _ = tg.EditMessageReplyMarkup(ctx, edit)
	// у одобренного превью кнопки «По расписанию» уже нет
	if _, waiting := hasAction(m.ReplyMarkup, "approve"); !waiting && slices.Contains([]string{"rewrite", "author", "reselect", "reframe"}, r.Action) {
		return "Готовим новую версию. Одобрение снято: новую нужно одобрить заново"
	}
	return map[string]string{"approve": "Одобрено по расписанию", "publish": "Поставлено на отправку", "reject": "Отклонено", "rewrite": "Готовим новую версию", "author": "Меняем автора", "reselect": "Подбираем другие тайтлы", "reframe": "Подбираем другие кадры, это займёт до пары минут"}[r.Action]
}

func (d digestTransport) editorialButton(ctx context.Context, tg *bot.Bot, u *models.Update) {
	q := u.CallbackQuery
	if q == nil {
		return
	}
	text := d.moderateEditorial(ctx, tg, q.Message.Message, &q.From, q.Data, "")
	_, _ = tg.AnswerCallbackQuery(ctx, &bot.AnswerCallbackQueryParams{CallbackQueryID: q.ID, Text: text})
}

func (d digestTransport) editorialNote(ctx context.Context, tg *bot.Bot, u *models.Update) {
	m := u.Message
	if m == nil || m.Chat.ID != d.chat || m.SenderChat != nil || m.From == nil || m.From.IsBot || m.ForwardOrigin != nil || strings.TrimSpace(m.Text) == "" {
		return
	}
	preview := m.ReplyToMessage
	if preview == nil || preview.From == nil || preview.From.ID != tg.ID() || preview.Chat.ID != d.chat {
		return
	}
	data, ok := hasAction(preview.ReplyMarkup, "rewrite")
	if !ok {
		return
	}
	text := "До 500 символов на замечание"
	if utf8.RuneCountInString(m.Text) <= 500 {
		text = d.moderateEditorial(ctx, tg, preview, m.From, data, strings.TrimSpace(m.Text))
	}
	_, _ = tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: d.chat, MessageThreadID: m.MessageThreadID, Text: text})
}
