package main

import (
	"context"
	"time"

	_ "time/tzdata" // зоны для форматирования дат пользователя: в минимальном образе их нет

	"github.com/go-telegram/bot"

	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/ametas/anime-digest/libs/go/spa"
)

func main() { botrun.Main(build) }

// build собирает бота-хаб для общего запуска (`libs/go/botrun`).
func build(rt *botrun.Runtime) (*botrun.App, error) {
	cfg, err := configFrom(rt.Cfg)
	if err != nil {
		return nil, err
	}
	h := &Hub{
		api:     rt.API,
		state:   redisState{c: rt.Redis},
		live:    spa.RedisStore{C: rt.Redis, Prefix: "hub:"},
		noRich:  !cfg.RichMessages,
		pending: redisPending{c: rt.Redis},
		mw:      botmw.New(botmw.Config{API: rt.API, BotCode: cfg.Name, Log: rt.Log}),
		cfg:     cfg,
		log:     rt.Log,
	}
	return &botrun.App{
		Options:    h.options,
		Attached:   func(tg *bot.Bot) { h.tg = tg },
		OnUsername: h.setUsername,
		Background: []func(context.Context, *bot.Bot){func(ctx context.Context, _ *bot.Bot) { h.runPending(ctx, 30*time.Second) }},
		// доменный стрим хаба: запросы подтверждения действий сайта (адресные, один экземпляр бота на событие)
		Extra:     []botrun.Consumer{{Stream: cfg.EventsStreamHub, Handler: h.handleDomainEvent}},
		StartInfo: []any{"admins", len(cfg.AdminIDs)},
	}, nil
}
