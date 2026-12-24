package botrun

import (
	"context"
	"log/slog"
	"time"

	"github.com/go-telegram/bot"
)

// registerAttempts и registerStep — повторы регистрации: с токеном-заглушкой getMe не проходит, и после нескольких попыток мы перестаём.
const (
	registerAttempts = 5
	registerStep     = 30 * time.Second
)

// RegisterSelf сообщает хабу Telegram username бота и включён ли его миниапп (getMe), чтобы другие боты строили ссылки на него.
// `register` — вызов API; `onUsername` (может быть nil) получает username до отправки в API.
func registerSelf(ctx context.Context, log *slog.Logger, tg *bot.Bot, step time.Duration,
	register func(ctx context.Context, username string, miniApp bool) error, onUsername func(string)) {
	for attempt := 1; attempt <= registerAttempts; attempt++ {
		callCtx, cancel := context.WithTimeout(ctx, 10*time.Second)
		me, err := tg.GetMe(callCtx)
		if err == nil && me.Username != "" {
			if onUsername != nil {
				onUsername(me.Username)
			}
			err = register(callCtx, me.Username, me.HasMainWebApp)
		}
		cancel()
		if err == nil {
			log.Info("registered in the hub registry")
			return
		}
		log.Warn("cannot register in the hub registry", "attempt", attempt, "err", err)
		select {
		case <-time.After(time.Duration(attempt) * step):
		case <-ctx.Done():
			return
		}
	}
}
