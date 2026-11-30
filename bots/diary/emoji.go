package main

// Премиум-эмодзи: библиотека `libs/go/emoji` читает набор через Bot API (`getStickerSet`) и кеширует его в Redis, чтобы рестарт и сбой
// Telegram не оставляли экраны без эмодзи (тогда работают обычные символы). В текстах и подписях кнопок пишем шорткоды `:имя:`
// (словарь — `emoji.Names`), экранный слой сам выбирает обычный символ, `<tg-emoji>` или иконку кнопки.

import (
	"context"
	"log/slog"
	"sort"
	"time"

	"github.com/go-telegram/bot"
	"github.com/redis/go-redis/v9"

	"github.com/ametas/anime-digest/libs/go/emoji"
)

// redisEmojiCache — кеш набора в Redis (общий для рестартов).
type redisEmojiCache struct{ c redis.Cmdable }

func (r redisEmojiCache) Get(ctx context.Context, key string) (string, bool) {
	v, err := r.c.Get(ctx, "diary:"+key).Result()
	return v, err == nil
}

func (r redisEmojiCache) Set(ctx context.Context, key, value string, ttl time.Duration) {
	_ = r.c.Set(ctx, "diary:"+key, value, ttl).Err()
}

// stickerSetFetcher читает набор через Bot API.
func stickerSetFetcher(tg *bot.Bot) emoji.Fetcher {
	return func(ctx context.Context, set string) ([]emoji.Item, error) {
		ss, err := tg.GetStickerSet(ctx, &bot.GetStickerSetParams{Name: set})
		if err != nil {
			return nil, err
		}
		items := make([]emoji.Item, 0, len(ss.Stickers))
		for _, st := range ss.Stickers {
			items = append(items, emoji.Item{Emoji: st.Emoji, ID: st.CustomEmojiID})
		}
		return items, nil
	}
}

// startEmoji запускает библиотеку: первая загрузка и ежесуточное обновление в фоне. В лог — какие имена словаря нашлись в наборе, а каких нет
// (для них остаются обычные символы): по этому списку правят `emoji.Names`.
func startEmoji(ctx context.Context, lib *emoji.Library, log *slog.Logger) {
	go lib.Run(ctx, 24*time.Hour, func(err error) {
		log.Warn("premium emoji set is not loaded: plain symbols are used", "err", err)
	})
	go func() {
		time.Sleep(10 * time.Second) // дать первой загрузке завершиться
		var missing []string
		for name := range emoji.Names {
			if lib.ID(name) == "" {
				missing = append(missing, name)
			}
		}
		sort.Strings(missing)
		log.Info("premium emoji", "names", len(emoji.Names), "without_icon", missing)
	}()
}
