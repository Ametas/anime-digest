package main

import (
	"context"
	"encoding/base64"
	"errors"
	"fmt"
	"strconv"
	"strings"
	"unicode/utf8"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/ametas/anime-digest/libs/go/config"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"
)

func (d digestTransport) attachEditorial(app *botrun.App, client func() *bot.Bot) {
	options := app.Options
	app.Options = func(extra ...bot.Option) []bot.Option {
		return options(append(extra, bot.WithCallbackQueryDataHandler("ed:", bot.MatchTypePrefix, d.editorialButton),
			bot.WithMessageTextHandler("", bot.MatchTypePrefix, d.editorialNote))...)
	}
	app.Extra = append(app.Extra, botrun.Consumer{
		Stream: config.Get("EDITORIAL_EVENTS_STREAM", "events.editorial"), Broadcast: true,
		Handler: func(ctx context.Context, ev redisconsumer.Event) error {
			if ev.Fields["topic"] != "editorial.ready" {
				return nil
			}
			return d.drainEditorial(ctx, client())
		},
	})
	app.Background = append(app.Background, func(ctx context.Context, tg *bot.Bot) {
		if err := d.drainEditorial(ctx, tg); err != nil {
			d.log.Error("editorial startup", "err", err)
		}
	})
}

func (d digestTransport) drainEditorial(ctx context.Context, tg *bot.Bot) error {
	for ctx.Err() == nil {
		r, err := d.api.EditorialExchange(ctx, apiclient.EditorialRequest{Action: "poll", Channel: d.channel})
		if err != nil {
			return err
		}
		if r.Task == nil {
			return nil
		}
		task := *r.Task
		id, err := d.sendEditorial(ctx, tg, task)
		if err != nil {
			d.log.Error("editorial delivery", "id", task.Id, "revision", task.Revision, "state", task.State, "err", err)
			id = 0
		}
		ack, err := d.api.EditorialExchange(ctx, apiclient.EditorialRequest{Action: string(task.State), Channel: d.channel, Id: task.Id, Revision: task.Revision, MessageId: int32(id)})
		if err != nil {
			return err
		}
		if !ack.Accepted {
			return errors.New("editorial acknowledgement rejected")
		}
	}
	return ctx.Err()
}

func controls(id int64, rev int32, approved bool) models.InlineKeyboardMarkup {
	btn := func(title, action string) models.InlineKeyboardButton {
		return models.InlineKeyboardButton{Text: title, CallbackData: fmt.Sprintf("ed:%s:%d:%d", action, id, rev)}
	}
	top := []models.InlineKeyboardButton{btn("Опубликовать сейчас", "publish")}
	if !approved {
		top = append(top, btn("По расписанию", "approve"))
	}
	return models.InlineKeyboardMarkup{InlineKeyboard: [][]models.InlineKeyboardButton{
		top, {btn("Переписать", "rewrite"), btn("Сменить автора", "author")}, {btn("Отклонить", "reject")},
	}}
}

func (d digestTransport) sendEditorial(ctx context.Context, tg *bot.Bot, t apiclient.EditorialTask) (int, error) {
	data, err := base64.StdEncoding.DecodeString(t.CoverBase64)
	if err != nil || len(data) == 0 || t.Markdown == "" {
		return 0, errors.New("invalid editorial content")
	}
	params := &bot.SendRichMessageParams{RichMessage: richPost(t.Markdown, data)}
	var key string
	switch t.State {
	case apiclient.EditorialStatePublishing:
		if d.channel >= 0 || d.channel == d.chat {
			return 0, errors.New("missing editorial channel")
		}
		params.ChatID = d.channel
	case apiclient.EditorialStateTesting, apiclient.EditorialStateReviewing:
		// До обновления API в очереди была только одна рубрика.
		if t.Rubric == "" && t.Topic == "" {
			t.Rubric, t.Topic = apiclient.Binge, "Залпом"
		}
		if t.Rubric == "" || strings.TrimSpace(t.Topic) == "" {
			return 0, errors.New("missing editorial topic")
		}
		name := "Тесты · " + t.Topic
		if t.State == apiclient.EditorialStateReviewing {
			name = "Редакция · " + t.Topic
			params.ReplyMarkup = controls(t.Id, t.Revision, false)
		}
		key = fmt.Sprintf("announcer:topic:%d:%s:%s", d.chat, t.Rubric, t.State)
		thread, err := d.topic(ctx, tg, key, name)
		if err != nil {
			return 0, err
		}
		params.ChatID = d.chat
		params.MessageThreadID = thread
	default:
		return 0, errors.New("unknown editorial state")
	}
	msg, err := tg.SendRichMessage(ctx, params)
	if err != nil {
		if key != "" && strings.Contains(strings.ToLower(err.Error()), "message thread not found") {
			d.cache.Del(ctx, key)
		}
		return 0, err
	}
	if msg == nil || msg.ID <= 0 {
		return 0, errors.New("missing editorial message id")
	}
	return msg.ID, nil
}

func parseEditorial(data string) (apiclient.EditorialRequest, bool) {
	var r apiclient.EditorialRequest
	parts := strings.Split(data, ":")
	if len(parts) != 4 || parts[0] != "ed" {
		return r, false
	}
	switch parts[1] {
	case "approve", "publish", "rewrite", "author", "reject":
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

// Сопоставляем кнопку с сообщением своего бота. API дополнительно проверяет
// привязку message_id к версии, поэтому старую клавиатуру нельзя переиспользовать.
func (d digestTransport) moderateEditorial(ctx context.Context, tg *bot.Bot, m *models.Message, user *models.User, data, note string) string {
	const stale = "Выпуск недоступен или уже изменён"
	r, valid := parseEditorial(data)
	if !valid || user == nil || user.IsBot || user.ID <= 0 || m == nil || m.Chat.ID != d.chat || m.ID <= 0 || m.ForwardOrigin != nil ||
		m.From == nil || !m.From.IsBot || tg.ID() <= 0 || m.From.ID != tg.ID() {
		return stale
	}
	member, err := tg.GetChatMember(ctx, &bot.GetChatMemberParams{ChatID: d.chat, UserID: user.ID})
	if err != nil || member == nil || (member.Type != models.ChatMemberTypeOwner && member.Type != models.ChatMemberTypeAdministrator) {
		return "Нужны права администратора чата"
	}
	r.Actor = user.ID
	r.Channel = d.channel
	r.MessageId = int32(m.ID)
	r.Note = note
	result, err := d.api.EditorialExchange(ctx, r)
	if err != nil || !result.Accepted {
		return stale
	}
	edit := &bot.EditMessageReplyMarkupParams{ChatID: d.chat, MessageID: m.ID}
	if r.Action == "approve" {
		edit.ReplyMarkup = controls(r.Id, r.Revision, true)
	}
	_, _ = tg.EditMessageReplyMarkup(ctx, edit)
	return map[string]string{"approve": "Одобрено по расписанию", "publish": "Поставлено на отправку", "reject": "Отклонено", "rewrite": "Готовим новую версию", "author": "Меняем автора"}[r.Action]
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
	if preview == nil || preview.ReplyMarkup == nil || preview.From == nil || preview.From.ID != tg.ID() || preview.Chat.ID != d.chat {
		return
	}
	for _, row := range preview.ReplyMarkup.InlineKeyboard {
		for _, button := range row {
			if !strings.HasPrefix(button.CallbackData, "ed:rewrite:") {
				continue
			}
			text := "До 500 символов на замечание"
			if utf8.RuneCountInString(m.Text) <= 500 {
				text = d.moderateEditorial(ctx, tg, preview, m.From, button.CallbackData, strings.TrimSpace(m.Text))
			}
			_, _ = tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: d.chat, MessageThreadID: m.MessageThreadID, Text: text})
			return
		}
	}
}
