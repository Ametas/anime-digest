package main

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"log/slog"
	"strconv"
	"strings"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/ametas/anime-digest/libs/go/config"
	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"
	"github.com/redis/go-redis/v9"
)

type digestTransport struct {
	chat, channel int64
	api           *apiclient.Hub
	cache         *redis.Client
	log           *slog.Logger
}

func attachDigest(rt *botrun.Runtime, app *botrun.App) error {
	raw := config.Get("MODERATION_CHAT_ID", "")
	if raw == "" {
		return nil
	}
	chat, err := strconv.ParseInt(raw, 10, 64)
	if err != nil || chat >= 0 {
		return errors.New("invalid MODERATION_CHAT_ID")
	}
	channel, err := strconv.ParseInt(config.Get("DIGEST_CHANNEL_ID", "0"), 10, 64)
	if err != nil || channel > 0 || channel == chat {
		return errors.New("invalid DIGEST_CHANNEL_ID")
	}
	d := digestTransport{chat, channel, rt.API, rt.Redis, rt.Log}
	options := app.Options
	app.Options = func(extra ...bot.Option) []bot.Option {
		return options(append(extra, bot.WithCallbackQueryDataHandler("morning:", bot.MatchTypePrefix, d.verdict))...)
	}
	app.Background = append(app.Background, d.run)
	return nil
}

func (d digestTransport) run(ctx context.Context, tg *bot.Bot) {
	ticker := time.NewTicker(15 * time.Second)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			reply, err := d.api.DigestExchange(ctx, apiclient.DigestRequest{Action: "poll", Channel: d.channel})
			if err != nil {
				d.log.Error("digest poll", "err", err)
				continue
			}
			if reply.Task == nil {
				continue
			}
			t := *reply.Task
			id, err := d.deliver(ctx, tg, t)
			if err != nil {
				d.log.Error("digest delivery", "id", t.Id, "state", t.State, "err", err)
				id = 0
			}
			ack, err := d.api.DigestExchange(ctx, apiclient.DigestRequest{Action: t.State, Channel: d.channel, Id: t.Id, MessageId: int32(id)})
			if err != nil || !ack.Accepted {
				d.log.Error("digest acknowledgement", "id", t.Id, "message_id", id, "err", err)
			}
		}
	}
}

// Один ключ на чат и формат. При ошибке никогда не отправляем в общую тему.
func (d digestTransport) topic(ctx context.Context, tg *bot.Bot, key, name string) (int, error) {
	id, err := d.cache.Get(ctx, key).Int()
	if err == nil && id > 0 {
		return id, nil
	}
	if err != nil && !errors.Is(err, redis.Nil) {
		return 0, err
	}
	topic, err := tg.CreateForumTopic(ctx, &bot.CreateForumTopicParams{ChatID: d.chat, Name: name})
	if err != nil {
		return 0, err
	}
	if topic.MessageThreadID <= 0 {
		return 0, errors.New("missing digest topic")
	}
	return topic.MessageThreadID, d.cache.Set(ctx, key, topic.MessageThreadID, 0).Err()
}

func (d digestTransport) deliver(ctx context.Context, tg *bot.Bot, t apiclient.DigestTask) (int, error) {
	id := int(t.MessageId)
	if t.State != "testing" && (d.channel >= 0 || d.channel == d.chat) {
		return 0, errors.New("missing digest channel")
	}
	switch t.State {
	case "pinning", "unpinning", "editing":
		if id <= 0 {
			return 0, errors.New("missing digest message")
		}
		switch t.State {
		case "pinning":
			_, err := tg.PinChatMessage(ctx, &bot.PinChatMessageParams{ChatID: d.channel, MessageID: id, DisableNotification: true})
			return id, err
		case "unpinning":
			_, err := tg.UnpinChatMessage(ctx, &bot.UnpinChatMessageParams{ChatID: d.channel, MessageID: id})
			return id, err
		default:
			_, err := tg.EditMessageCaption(ctx, &bot.EditMessageCaptionParams{ChatID: d.channel, MessageID: id, Caption: t.Caption})
			return id, err
		}
	case "testing", "reviewing", "publishing":
	default:
		return 0, errors.New("unknown digest state")
	}
	data, err := cover(t.Author, t.DateLabel)
	if err != nil {
		return 0, err
	}
	params := &bot.SendPhotoParams{Photo: &models.InputFileUpload{Filename: "digest.jpg", Data: bytes.NewReader(data)}, Caption: t.Caption}
	var key string
	if t.State == "publishing" {
		params.ChatID = d.channel
	} else {
		name := "Тесты · Утренний дайджест"
		if t.State == "reviewing" {
			name = "Редакция · Утренний дайджест"
			params.ReplyMarkup = models.InlineKeyboardMarkup{InlineKeyboard: [][]models.InlineKeyboardButton{{
				{Text: "Одобрить выпуск", CallbackData: fmt.Sprintf("morning:approve:%d", t.Id)},
				{Text: "Отклонить", CallbackData: fmt.Sprintf("morning:reject:%d", t.Id)},
			}}}
		}
		key = fmt.Sprintf("announcer:topic:%d:morning:%s", d.chat, t.State)
		thread, err := d.topic(ctx, tg, key, name)
		if err != nil {
			return 0, err
		}
		params.ChatID = d.chat
		params.MessageThreadID = thread
	}
	msg, err := tg.SendPhoto(ctx, params)
	if err != nil {
		if key != "" && strings.Contains(strings.ToLower(err.Error()), "message thread not found") {
			d.cache.Del(ctx, key)
		}
		return 0, err
	}
	return msg.ID, nil
}

func (d digestTransport) verdict(ctx context.Context, tg *bot.Bot, u *models.Update) {
	q := u.CallbackQuery
	text := "Выпуск недоступен"
	defer func() {
		_, _ = tg.AnswerCallbackQuery(ctx, &bot.AnswerCallbackQueryParams{CallbackQueryID: q.ID, Text: text})
	}()
	m := q.Message.Message
	parts := strings.Split(q.Data, ":")
	if m == nil || m.Chat.ID != d.chat || len(parts) != 3 || (parts[1] != "approve" && parts[1] != "reject") {
		return
	}
	id, err := strconv.ParseInt(parts[2], 10, 64)
	if err != nil {
		return
	}
	member, err := tg.GetChatMember(ctx, &bot.GetChatMemberParams{ChatID: d.chat, UserID: q.From.ID})
	if err != nil || member == nil || (member.Type != models.ChatMemberTypeOwner && member.Type != models.ChatMemberTypeAdministrator) {
		text = "Нужны права администратора чата"
		return
	}
	reply, err := d.api.DigestExchange(ctx, apiclient.DigestRequest{Action: parts[1], Id: id, Channel: d.channel})
	if err != nil || !reply.Accepted {
		return
	}
	text = "Отклонено"
	if parts[1] == "approve" {
		text = "Одобрено"
	}
	_, _ = tg.EditMessageReplyMarkup(ctx, &bot.EditMessageReplyMarkupParams{ChatID: d.chat, MessageID: m.ID})
}
