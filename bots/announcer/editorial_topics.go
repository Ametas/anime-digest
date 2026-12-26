package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"
)

type topicEvent struct {
	ID       int64    `json:"id"`
	Rubric   string   `json:"rubric"`
	Topic    string   `json:"topic"` // название рубрики
	Question string   `json:"question"`
	Angle    string   `json:"angle"`
	Options  []string `json:"options"`
	Source   string   `json:"source"`
	Facts    []struct {
		Fact string `json:"fact"`
	} `json:"facts"`
}

// Текст карточки: у темы с опросом — варианты ответа, у темы по статье — найденные факты.
func (t topicEvent) text() string {
	parts := []string{"Тема · " + t.Topic, t.Question, t.Angle}
	points := slices.Clone(t.Options)
	for _, f := range t.Facts {
		points = append(points, f.Fact)
	}
	if len(points) > 0 {
		parts = append(parts, "• "+strings.Join(points, "\n• "))
	}
	if t.Source != "" {
		parts = append(parts, t.Source)
	}
	text := []rune(strings.Join(parts, "\n\n"))
	return string(text[:min(len(text), telegramText)])
}

// Предел текста одного сообщения Telegram.
const telegramText = 4096

// Тему предложила модель: показываем её в теме рубрики с двумя кнопками.
func (d digestTransport) proposeTopic(ctx context.Context, tg *bot.Bot, data string) error {
	var t topicEvent
	if err := json.Unmarshal([]byte(data), &t); err != nil || t.ID <= 0 || t.Question == "" || t.Rubric == "" || t.Topic == "" {
		d.log.Error("editorial topic", "data", data, "err", err)
		return nil
	}
	thread, key, err := d.editorialTopic(ctx, tg, t.Rubric, t.Topic, apiclient.EditorialStateReviewing)
	if err != nil {
		return err
	}
	_, err = tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: d.chat, MessageThreadID: thread, Text: t.text(), DisableNotification: true, LinkPreviewOptions: noPreview,
		ReplyMarkup: models.InlineKeyboardMarkup{InlineKeyboard: [][]models.InlineKeyboardButton{{
			{Text: "Берём", CallbackData: fmt.Sprintf("et:yes:%d", t.ID)},
			{Text: "Не то", CallbackData: fmt.Sprintf("et:no:%d", t.ID)},
		}}}})
	if err != nil {
		d.forgetTopic(ctx, key, err)
	}
	return err
}

func parseTopic(data string) (id int64, approve, ok bool) {
	parts := strings.Split(data, ":")
	if len(parts) != 3 || parts[0] != "et" || (parts[1] != "yes" && parts[1] != "no") {
		return 0, false, false
	}
	id, err := strconv.ParseInt(parts[2], 10, 64)
	return id, parts[1] == "yes", err == nil && id > 0
}

func (d digestTransport) topicButton(ctx context.Context, tg *bot.Bot, u *models.Update) {
	q := u.CallbackQuery
	if q == nil {
		return
	}
	text := d.decideTopic(ctx, tg, q)
	_, _ = tg.AnswerCallbackQuery(ctx, &bot.AnswerCallbackQueryParams{CallbackQueryID: q.ID, Text: text})
}

func (d digestTransport) decideTopic(ctx context.Context, tg *bot.Bot, q *models.CallbackQuery) string {
	id, approve, ok := parseTopic(q.Data)
	m := q.Message.Message
	if !ok || !d.ownMessage(tg, m) {
		return "Тема недоступна"
	}
	if !d.isModerator(ctx, tg, &q.From) {
		return "Нужны права администратора чата"
	}
	r, err := d.api.EditorialTopic(ctx, apiclient.EditorialTopicRequest{Channel: d.channel, Id: id, Approve: approve, Actor: q.From.ID})
	if err != nil {
		d.log.Error("editorial topic verdict", "id", id, "err", err)
		return "Не удалось сохранить решение, попробуйте ещё раз"
	}
	verdict := "Тема принята"
	if !approve {
		verdict = "Тема отклонена"
	}
	if !r.Accepted {
		verdict = "Тема уже решена"
	}
	// Решение остаётся в сообщении, кнопки больше не нужны.
	_, _ = tg.EditMessageText(ctx, &bot.EditMessageTextParams{ChatID: d.chat, MessageID: m.ID, Text: m.Text + "\n\n" + verdict, LinkPreviewOptions: noPreview})
	return verdict
}

// Карточка источника под сообщением не нужна: важен сам текст.
var noPreview = &models.LinkPreviewOptions{IsDisabled: new(true)}

// Факты с цитатами под превью. Это справка для модератора: сбой не мешает одобрить выпуск.
func (d digestTransport) sendEvidence(ctx context.Context, tg *bot.Bot, preview *bot.SendRichMessageParams, messageID int, text string) {
	_, err := tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: preview.ChatID, MessageThreadID: preview.MessageThreadID, Text: text,
		DisableNotification: true, LinkPreviewOptions: noPreview,
		ReplyParameters: &models.ReplyParameters{MessageID: messageID, AllowSendingWithoutReply: true}})
	if err != nil {
		d.log.Error("editorial evidence", "message_id", messageID, "err", err)
	}
}

// Опрос идёт отдельным сообщением вслед за постом. Ошибка не отменяет пост: API узнает, что опроса нет.
func (d digestTransport) sendPoll(ctx context.Context, tg *bot.Bot, post *bot.SendRichMessageParams, messageID int, poll apiclient.EditorialPoll) int32 {
	params := &bot.SendPollParams{ChatID: post.ChatID, MessageThreadID: post.MessageThreadID, Question: poll.Question,
		ReplyParameters: &models.ReplyParameters{MessageID: messageID, AllowSendingWithoutReply: true}}
	for _, option := range poll.Options {
		params.Options = append(params.Options, models.InputPollOption{Text: option})
	}
	msg, err := tg.SendPoll(ctx, params)
	if err != nil || msg == nil {
		d.log.Error("editorial poll", "message_id", messageID, "err", err)
		return 0
	}
	return int32(msg.ID)
}

// Закрывает опрос и передаёт голоса. Telegram отдаёт итог закрытия один раз, поэтому до подтверждения API храним его в Redis.
func (d digestTransport) closePoll(ctx context.Context, tg *bot.Bot, data string) error {
	var p struct {
		ID      int64 `json:"id"`
		PollID  int   `json:"poll_id"`
		Channel int64 `json:"channel"`
	}
	err := json.Unmarshal([]byte(data), &p)
	// опрос закрываем там, где он вышел; без адреса — в основном канале, как до появления второго
	for _, c := range d.each() {
		if p.Channel != 0 && c.channel == p.Channel {
			d = c
		}
	}
	if err != nil || p.ID <= 0 || p.PollID <= 0 || d.channel >= 0 || (p.Channel != 0 && p.Channel != d.channel) {
		d.log.Error("editorial poll event", "data", data, "err", err)
		return nil
	}
	key := fmt.Sprintf("announcer:votes:%d:%d", d.channel, p.PollID)
	var votes []int32
	if raw, err := d.cache.Get(ctx, key).Bytes(); err != nil || json.Unmarshal(raw, &votes) != nil {
		poll, err := tg.StopPoll(ctx, &bot.StopPollParams{ChatID: d.channel, MessageID: p.PollID})
		if errors.Is(err, bot.ErrorBadRequest) {
			// опрос удалён или закрыт вручную: повтор не поможет
			d.log.Error("editorial poll cannot be closed", "id", p.ID, "err", err)
			return nil
		}
		if err != nil {
			return err
		}
		votes = make([]int32, 0, len(poll.Options))
		for _, option := range poll.Options {
			votes = append(votes, int32(option.VoterCount))
		}
		raw, _ := json.Marshal(votes)
		if err := d.cache.Set(ctx, key, raw, 7*24*time.Hour).Err(); err != nil {
			d.log.Error("editorial votes cache", "id", p.ID, "err", err)
		}
	}
	_, err = d.api.EditorialVotes(ctx, apiclient.EditorialVotes{Channel: d.channel, Id: p.ID, Votes: votes})
	return err
}
