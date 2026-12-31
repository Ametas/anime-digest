package main

import (
	"bytes"
	"context"
	"encoding/base64"
	"errors"
	"fmt"
	"log/slog"
	"strconv"
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/ametas/anime-digest/libs/go/config"
	"github.com/ametas/anime-digest/libs/go/digestcover"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"
	"github.com/redis/go-redis/v9"
)

type digestTransport struct {
	chat, channel int64
	manga         int64 // канал манги; 0 — его нет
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
	manga, err := strconv.ParseInt(config.Get("MANGA_CHANNEL_ID", "0"), 10, 64)
	if err != nil || manga > 0 || manga == chat || (manga != 0 && manga == channel) {
		return errors.New("invalid MANGA_CHANNEL_ID")
	}
	// Очереди канала ведёт отдельный сервис: редакция и дайджест не зависят от api и наоборот.
	publisher, err := apiclient.NewHub(config.Get("PUBLISHER_URL", "http://publisher:8080"), rt.Cfg.ServiceToken)
	if err != nil {
		return err
	}
	d := digestTransport{chat, channel, manga, publisher, rt.Redis, rt.Log}
	options := app.Options
	app.Options = func(extra ...bot.Option) []bot.Option {
		return options(append(extra, bot.WithCallbackQueryDataHandler("morning:", bot.MatchTypePrefix, d.verdict))...)
	}
	// Одно событие будит обработчик всей очереди. Повтор безопасен благодаря захвату в API.
	var client *bot.Bot
	app.Attached = func(tg *bot.Bot) { client = tg }
	d.attachChannel(app)
	d.attachEditorial(app, func() *bot.Bot { return client })
	app.Extra = append(app.Extra, botrun.Consumer{
		Stream: config.Get("DIGEST_EVENTS_STREAM", "events.digest"), Broadcast: true,
		Handler: func(ctx context.Context, ev redisconsumer.Event) error {
			if ev.Fields["topic"] != "digest.ready" {
				return nil
			}
			return d.drain(ctx, client)
		},
	})
	app.Background = append(app.Background, func(ctx context.Context, tg *bot.Bot) {
		if err := d.drain(ctx, tg); err != nil {
			d.log.Error("digest startup", "err", err)
		}
	})
	return nil
}

// Каналы, которые ведёт бот. Очередь, рубрики и модерация у них общие, отличается только адрес, поэтому дальше каждый работает как единственный.
func (d digestTransport) each() []digestTransport {
	all := []digestTransport{d}
	if d.manga < 0 {
		m := d
		m.channel, m.manga = d.manga, 0
		all = append(all, m)
	}
	return all
}

func (d digestTransport) drain(ctx context.Context, tg *bot.Bot) error {
	for ctx.Err() == nil {
		reply, err := d.api.DigestExchange(ctx, apiclient.DigestRequest{Action: "poll", Channel: d.channel})
		if err != nil {
			return err
		}
		if reply.Task == nil {
			return nil
		}
		t := *reply.Task
		id, err := d.deliver(ctx, tg, t)
		refused := false
		if err != nil {
			refused = notDelivered(err)
			d.log.Error("digest delivery", "id", t.Id, "state", t.State, "refused", refused, "err", err)
			id = 0
		}
		ack, err := d.api.DigestExchange(ctx, apiclient.DigestRequest{Action: t.State, Channel: d.channel, Id: t.Id, MessageId: int32(id), Refused: &refused})
		if err != nil || !ack.Accepted {
			d.log.Error("digest acknowledgement", "id", t.Id, "message_id", id, "err", err)
			return err
		}
	}
	return ctx.Err()
}

func digestImage(t apiclient.DigestTask) ([]byte, error) {
	if t.CoverBase64 == nil {
		// Только для выпусков, одобренных до миграции 0058.
		return digestcover.Render(digestcover.Digest(t.Author, t.DateLabel, ""))
	}
	return base64.StdEncoding.DecodeString(*t.CoverBase64)
}

// Пост с обложкой (`cover` в тексте) и слайдами карусели, если они есть (`slide1`, `slide2`…).
func richPost(markdown string, cover []byte, slides ...[]byte) models.InputRichMessage {
	post := models.InputRichMessage{Markdown: markdown, SkipEntityDetection: true}
	attach := func(id string, data []byte) {
		post.Media = append(post.Media, models.InputRichMessageMedia{
			ID:    id,
			Media: &models.InputMediaPhoto{Media: "attach://" + id + ".jpg", MediaAttachment: bytes.NewReader(data)},
		})
	}
	attach("cover", cover)
	for i, data := range slides {
		attach(fmt.Sprintf("slide%d", i+1), data)
	}
	return post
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
		return 0, fmt.Errorf("%w: missing digest channel", errNotSent)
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
			if t.Markdown == nil {
				return 0, errors.New("missing rich message")
			}
			data, err := digestImage(t)
			if err != nil {
				return 0, err
			}
			rich := richPost(*t.Markdown, data)
			_, err = tg.EditMessageText(ctx, &bot.EditMessageTextParams{ChatID: d.channel, MessageID: id, RichMessage: &rich})
			return id, err
		}
	case "testing", "reviewing", "publishing":
	default:
		return 0, errors.New("unknown digest state")
	}
	data, err := digestImage(t)
	if err != nil {
		return 0, fmt.Errorf("%w: %w", errNotSent, err)
	}
	params := &bot.SendRichMessageParams{}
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
			return 0, fmt.Errorf("%w: %w", errNotSent, err)
		}
		params.ChatID = d.chat
		params.MessageThreadID = thread
	}
	var msg *models.Message
	if t.Markdown == nil {
		// Начатые до миграции выпуски остаются фотографиями.
		msg, err = tg.SendPhoto(ctx, &bot.SendPhotoParams{ChatID: params.ChatID, MessageThreadID: params.MessageThreadID, ReplyMarkup: params.ReplyMarkup, Photo: &models.InputFileUpload{Filename: "digest.jpg", Data: bytes.NewReader(data)}, Caption: t.Caption})
	} else {
		params.RichMessage = richPost(*t.Markdown, data)
		msg, err = tg.SendRichMessage(ctx, params)
	}
	if err != nil {
		d.forgetTopic(ctx, key, err)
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
