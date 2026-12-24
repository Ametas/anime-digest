package main

import (
	"context"
	"fmt"
	"log/slog"
	"strconv"
	"strings"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/ametas/anime-digest/libs/go/config"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

func init() {
	i18n.Register("ru", map[string]string{
		"tpl.pong":        "pong",
		"tpl.api_down":    "API недоступен, попробуйте позже",
		"tpl.plan":        "Ваш тариф: {plan}{until}",
		"tpl.plan_until":  ", действует до {date}",
		"tpl.feature":     "• {key}: {value}",
		"tpl.unlimited":   "без ограничений",
		"tpl.off":         "недоступно на вашем тарифе",
		"tpl.on":          "доступно",
		"tpl.used_of":     "{used} из {limit}",
		"tpl.used":        "использовано {used}",
		"tpl.use_usage":   "Использовано: {used}{of}",
		"tpl.use_example": "Укажите ключ лимита, например: /use diary.max_entries",
	})
}

// HubAPI — то, что бот использует от клиента хаба. Реализация — *apiclient.Hub; в тестах подставляется заглушка.
type HubAPI interface {
	botmw.API
	Ping(ctx context.Context) (*apiclient.Pong, error)
	Entitlements(ctx context.Context) (*apiclient.Entitlements, error)
	Consume(ctx context.Context, key string, amount int64) (*apiclient.UsageResult, error)
	// SiteVerdict — вердикт по сайту из ссылки «где смотрел» (токен бота модерации).
	SiteVerdict(ctx context.Context, siteID, moderatorTelegramID int64, approve bool) (*apiclient.SiteReview, error)
}

// build собирает бота для общего запуска (`libs/go/botrun`): запуск, healthcheck, консьюмер и регистрация в хабе — там.
func build(rt *botrun.Runtime) (*botrun.App, error) {
	chatID, err := parseChatID(config.Get("MODERATION_CHAT_ID", ""))
	if err != nil {
		return nil, err
	}
	b := &Bot{
		api:       rt.API,
		mw:        botmw.New(botmw.Config{API: rt.API, BotCode: rt.Cfg.Name, Log: rt.Log, Groups: true}),
		log:       rt.Log,
		chatID:    chatID,
		topicName: config.Get("MODERATION_TOPIC_NAME", "Проверка сайтов"),
		kv:        redisKV{c: rt.Redis},
		now:       time.Now,
	}
	return &botrun.App{
		Options:  b.options,
		Events:   b.handleEvent,
		Attached: func(tg *bot.Bot) { b.tg = tg },
		// Доменный стрим модерации: записи без адресата (проверка сайтов из ссылок дневника).
		Extra:      []botrun.Consumer{{Stream: config.Get("MODERATION_EVENTS_STREAM", "events.moderation"), Handler: b.handleDomainEvent, Broadcast: true}},
		Background: []func(context.Context, *bot.Bot){b.startup},
		StartInfo:  []any{"chat", chatID},
	}, nil
}

// parseChatID читает MODERATION_CHAT_ID (id супергруппы с топиками, обычно отрицательный); пусто — не задан.
func parseChatID(raw string) (int64, error) {
	raw = strings.TrimSpace(raw)
	if raw == "" {
		return 0, nil
	}
	id, err := strconv.ParseInt(raw, 10, 64)
	if err != nil || id == 0 {
		return 0, fmt.Errorf("MODERATION_CHAT_ID must be a Telegram chat id like -1001234567890, got %q", raw)
	}
	return id, nil
}

// Bot — обработчики команд. Бизнес-логику нового бота добавляем сюда.
type Bot struct {
	api HubAPI
	mw  *botmw.Middleware
	log *slog.Logger

	// Проверка сайтов (review.go).
	chatID    int64 // MODERATION_CHAT_ID; 0 — чат не настроен
	topicName string
	kv        kvStore
	tg        *bot.Bot // клиент Telegram, выставляется при запуске (Attached)
	now       func() time.Time
}

// options собирает опции Telegram-клиента: middleware, нужные апдейты и команды.
// Одна и та же сборка используется в main и в тестах.
func (b *Bot) options(extra ...bot.Option) []bot.Option {
	opts := []bot.Option{
		// Не ходим в getMe при создании: контейнер остаётся живым и с токеном-заглушкой,
		// а ошибки Telegram видны в логах long polling.
		bot.WithSkipGetMe(),
		bot.WithErrorsHandler(func(err error) { b.log.Error("telegram", "err", err) }),
		bot.WithAllowedUpdates(botmw.AllowedUpdates),
		bot.WithMiddlewares(b.mw.Wrap),
		bot.WithMessageTextHandler("start", bot.MatchTypeCommandStartOnly, b.handleStart),
		bot.WithMessageTextHandler("plan", bot.MatchTypeCommandStartOnly, b.handlePlan),
		bot.WithMessageTextHandler("use", bot.MatchTypeCommandStartOnly, b.handleUse),
		bot.WithCallbackQueryDataHandler(cbVerdict+":", bot.MatchTypePrefix, b.handleVerdict),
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

// handlePlan показывает тариф и фичи с остатками лимитов (данные из API всегда свежие).
func (b *Bot) handlePlan(ctx context.Context, tg *bot.Bot, update *models.Update) {
	s := botmw.SessionFrom(ctx)
	if s == nil {
		return
	}
	ent, err := b.api.Entitlements(ctx)
	if err != nil {
		b.log.Error("entitlements", "request_id", s.RequestID, "err", err)
		b.reply(ctx, tg, s, i18n.T(s.Lang, "tpl.api_down"))
		return
	}
	until := ""
	if ent.Plan.EndsAt != nil {
		until = i18n.T(s.Lang, "tpl.plan_until", "date", ent.Plan.EndsAt.Format("02.01.2006"))
	}
	lines := []string{i18n.T(s.Lang, "tpl.plan", "plan", ent.Plan.Name, "until", until)}
	for _, f := range ent.Features {
		value := i18n.T(s.Lang, "tpl.on")
		switch {
		case !f.Enabled:
			value = i18n.T(s.Lang, "tpl.off")
		case f.Kind == "limit" && f.Limit == nil:
			value = i18n.T(s.Lang, "tpl.unlimited")
		case f.Kind == "limit":
			value = i18n.T(s.Lang, "tpl.used_of", "used", deref(f.Used), "limit", *f.Limit)
		}
		lines = append(lines, i18n.T(s.Lang, "tpl.feature", "key", f.Key, "value", value))
	}
	b.reply(ctx, tg, s, strings.Join(lines, "\n"))
}

func deref(v *int64) int64 {
	if v == nil {
		return 0
	}
	return *v
}

// handleUse потребляет лимит (`/use diary.max_entries`). Исчерпан лимит или фича недоступна на тарифе:
// общий хелпер отвечает пользователю и показывает кнопку «Купить Pro» в бота-хаб.
func (b *Bot) handleUse(ctx context.Context, tg *bot.Bot, update *models.Update) {
	s := botmw.SessionFrom(ctx)
	if s == nil {
		return
	}
	fields := strings.Fields(update.Message.Text)
	if len(fields) < 2 {
		b.reply(ctx, tg, s, i18n.T(s.Lang, "tpl.use_example"))
		return
	}
	res, err := b.api.Consume(ctx, fields[1], 1)
	if err != nil {
		if !b.mw.ReplyAPIError(ctx, tg, s, err) {
			b.log.Error("consume", "request_id", s.RequestID, "err", err)
			b.reply(ctx, tg, s, i18n.T(s.Lang, "tpl.api_down"))
		}
		return
	}
	of := ""
	if res.Limit != nil {
		of = fmt.Sprintf(" из %d", *res.Limit)
	}
	b.reply(ctx, tg, s, i18n.T(s.Lang, "tpl.use_usage", "used", res.Used, "of", of))
}

// handleEvent получает события API из Redis Stream, адресованные этому боту.
// Заготовка: пока только логирует. Бизнес-обработчики добавляются здесь по type.
func (b *Bot) handleEvent(_ context.Context, ev redisconsumer.Event) error {
	b.log.Info("event received", "id", ev.ID, "type", ev.Type, "payload", ev.Payload)
	return nil
}
