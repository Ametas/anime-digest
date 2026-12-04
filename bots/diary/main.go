package main

import (
	"context"
	"net/http"

	"github.com/go-telegram/bot"

	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/ametas/anime-digest/libs/go/emoji"
)

func main() { botrun.Main(build) }

// build собирает бота-дневник для общего запуска (`libs/go/botrun`).
func build(rt *botrun.Runtime) (*botrun.App, error) {
	cfg := configFrom(rt.Cfg)
	b := &Bot{
		api:   rt.API,
		store: newRedisStore(rt.Redis),
		mw:    botmw.New(botmw.Config{API: rt.API, BotCode: cfg.Name, Log: rt.Log}),
		log:   rt.Log,
		bg:    rt.Ctx,

		noRich: !cfg.RichMessages,
		dedup:  redisDedup{c: rt.Redis, prefix: "dedup:diary"},
	}
	return &botrun.App{
		Options: b.options,
		Attached: func(tg *bot.Bot) {
			b.tg = tg
			b.files = telegramFiles(tg, &http.Client{Timeout: fileDownloadTimeout})
			if cfg.PremiumEmoji {
				b.emoji = emoji.New(cfg.EmojiSet, stickerSetFetcher(tg), redisEmojiCache{c: rt.Redis})
				if cfg.EmojiSet == emoji.DefaultSet {
					b.emoji.WithPinned() // закреплённые алиасы (libs/go/emoji/pinned.go) написаны под набор по умолчанию
				}
				startEmoji(rt.Ctx, b.emoji, rt.Log)
			}
		},
		Events: b.handleEvent,
		// Доменные события дневника (уведомление о выходе озвучки): записи без адресата, обрабатываются все, повторы отсекает дедупликация по event_id.
		Extra:      []botrun.Consumer{{Stream: cfg.DomainStream, Handler: b.handleDomainEvent, Broadcast: true}},
		Background: []func(context.Context, *bot.Bot){func(ctx context.Context, tg *bot.Bot) { b.setCommands(ctx, tg) }},
		OnUsername: func(u string) { botUsername.Store(&u) },
	}, nil
}
