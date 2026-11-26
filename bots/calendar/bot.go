package main

import (
	"context"
	"fmt"
	"log/slog"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

// Bot — обработчики команд. Единственная зависимость от внешнего мира — клиент API.
type Bot struct {
	api *apiclient.ClientWithResponses
	log *slog.Logger
}

// handleStart отвечает на /start: дёргает /v1/ping в API и отвечает «pong».
func (b *Bot) handleStart(ctx context.Context, tg *bot.Bot, update *models.Update) {
	if update.Message == nil || update.Message.From == nil {
		return
	}
	userID := update.Message.From.ID
	text := "pong"
	if err := b.ping(ctx, userID); err != nil {
		b.log.Error("api ping failed", "telegram_id", userID, "err", err)
		text = "API недоступен, попробуйте позже"
	}
	if _, err := tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: update.Message.Chat.ID, Text: text}); err != nil {
		b.log.Error("send message", "err", err)
	}
}

func (b *Bot) ping(ctx context.Context, telegramID int64) error {
	resp, err := b.api.PingWithResponse(ctx, &apiclient.PingParams{XTelegramId: telegramID})
	if err != nil {
		return err
	}
	if resp.JSON200 == nil || !resp.JSON200.Pong {
		return fmt.Errorf("unexpected api response: %s", resp.Status())
	}
	b.log.Info("api ping ok", "telegram_id", telegramID, "user_id", resp.JSON200.UserId)
	return nil
}

// handleEvent получает события API из Redis Stream, адресованные этому боту.
// Заготовка: пока только логирует. Бизнес-обработчики добавляются здесь по type.
func (b *Bot) handleEvent(_ context.Context, ev redisconsumer.Event) error {
	b.log.Info("event received", "id", ev.ID, "type", ev.Type, "payload", ev.Payload)
	return nil
}
