package main

import (
	"context"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

// handleEvent получает адресные события API. Пока только логирует тип (содержимое не пишем: оно может быть персональным).
func (b *Bot) handleEvent(_ context.Context, ev redisconsumer.Event) error {
	b.log.Info("event received", "id", ev.ID, "type", ev.Type)
	return nil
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
