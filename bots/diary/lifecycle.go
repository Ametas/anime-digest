package main

import (
	"context"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

// handleEvent получает адресные события API. Пока только логирует тип (содержимое не пишем: оно может быть персональным).
func (b *Bot) handleEvent(_ context.Context, ev redisconsumer.Event) error {
	b.log.Info("event received", "id", ev.ID, "type", ev.Type)
	return nil
}

// registerSelf сообщает хабу Telegram username бота, чтобы другие боты могли строить ссылки на него.
func (b *Bot) registerSelf(ctx context.Context, tg *bot.Bot) {
	for attempt := 1; attempt <= 5; attempt++ {
		callCtx, cancel := context.WithTimeout(ctx, 10*time.Second)
		me, err := tg.GetMe(callCtx)
		if err == nil && me.Username != "" {
			_, err = b.api.RegisterSelf(callCtx, me.Username)
			botUsername.Store(&me.Username)
		}
		cancel()
		if err == nil {
			b.log.Info("registered in the hub registry")
			return
		}
		b.log.Warn("cannot register in the hub registry", "attempt", attempt, "err", err)
		select {
		case <-time.After(time.Duration(attempt) * 30 * time.Second):
		case <-ctx.Done():
			return
		}
	}
}

// setCommands регистрирует команды бота (меню «/» в Telegram).
func (b *Bot) setCommands(ctx context.Context, tg *bot.Bot) {
	cmds := []models.BotCommand{
		{Command: "start", Description: "Открыть дневник"},
		{Command: "menu", Description: "Главное меню"},
		{Command: "search", Description: "Найти аниме"},
		{Command: "list", Description: "Мои списки"},
		{Command: "stats", Description: "Статистика"},
		{Command: "notify", Description: "Мои уведомления"},
		{Command: "import", Description: "Импорт из Shikimori"},
		{Command: "help", Description: "Справка"},
	}
	if _, err := tg.SetMyCommands(ctx, &bot.SetMyCommandsParams{Commands: cmds}); err != nil {
		b.log.Warn("setMyCommands failed", "err", err)
	}
}
