package main

import (
	"context"
	"log/slog"
	"slices"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

func init() {
	i18n.Register("ru", map[string]string{
		"tpl.pong":     "pong",
		"tpl.api_down": "API недоступен, попробуйте позже",
	})
}

// HubAPI — то, что бот использует от клиента хаба. Реализация — *apiclient.Hub; в тестах подставляется заглушка.
type HubAPI interface {
	botmw.API
	Ping(ctx context.Context) (*apiclient.Pong, error)
}

// build собирает бота для общего запуска (`libs/go/botrun`): запуск, healthcheck, консьюмер и регистрация в хабе — там.
func build(rt *botrun.Runtime) (*botrun.App, error) {
	b := &Bot{
		api: rt.API,
		mw:  botmw.New(botmw.Config{API: rt.API, BotCode: rt.Cfg.Name, Log: rt.Log, Groups: true}),
		log: rt.Log,
	}
	app := &botrun.App{Options: b.options, Events: b.handleEvent, Unlisted: true}
	if err := attachDigest(rt, app); err != nil {
		return nil, err
	}
	return app, nil
}

// Bot — обработчики команд. Бизнес-логику нового бота добавляем сюда.
type Bot struct {
	api HubAPI
	mw  *botmw.Middleware
	log *slog.Logger
}

// options собирает опции Telegram-клиента: middleware, нужные апдейты и команды.
// Одна и та же сборка используется в main и в тестах.
func (b *Bot) options(extra ...bot.Option) []bot.Option {
	opts := []bot.Option{
		// Не ходим в getMe при создании: контейнер остаётся живым и с токеном-заглушкой,
		// а ошибки Telegram видны в логах long polling.
		bot.WithSkipGetMe(),
		bot.WithErrorsHandler(func(err error) { b.log.Error("telegram", "err", err) }),
		bot.WithAllowedUpdates(append(slices.Clone(botmw.AllowedUpdates), "channel_post", "edited_channel_post")),
		bot.WithMiddlewares(b.mw.Wrap),
		bot.WithMessageTextHandler("start", bot.MatchTypeCommandStartOnly, b.handleStart),
	}
	return append(opts, extra...)
}

func (b *Bot) reply(ctx context.Context, tg *bot.Bot, s *botmw.Session, text string) {
	if _, err := tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: s.ChatID, Text: text}); err != nil {
		b.log.Error("send message", "request_id", s.RequestID, "err", err)
	}
}

// handleStart отвечает на /start «pong»: к этому моменту middleware уже создал пользователя и обновил статус бота.
func (b *Bot) handleStart(ctx context.Context, tg *bot.Bot, update *models.Update) {
	s := botmw.SessionFrom(ctx)
	if s == nil {
		return
	}
	text := i18n.T(s.Lang, "tpl.pong")
	if _, err := b.api.Ping(ctx); err != nil {
		b.log.Error("api ping failed", "request_id", s.RequestID, "err", err)
		text = i18n.T(s.Lang, "tpl.api_down")
	}
	b.reply(ctx, tg, s, text)
}

// handleEvent получает события API из Redis Stream, адресованные этому боту.
// Заготовка: пока только логирует. Бизнес-обработчики добавляются здесь по type.
func (b *Bot) handleEvent(_ context.Context, ev redisconsumer.Event) error {
	b.log.Info("event received", "id", ev.ID, "type", ev.Type, "payload", ev.Payload)
	return nil
}
