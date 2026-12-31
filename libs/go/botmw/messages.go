package botmw

import (
	"context"
	"fmt"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

func init() {
	i18n.Register("ru", map[string]string{
		"mw.btn_buy_pro":         "⭐ Купить Pro",
		"mw.btn_open_hub":        "Открыть хаб",
		"mw.limit_exhausted":     "Лимит исчерпан: {feature} (использовано {used} из {limit}). На тарифе Pro лимиты выше.",
		"mw.limit_exhausted_any": "Лимит исчерпан: {feature}. На тарифе Pro лимиты выше.",
		"mw.feature_unavailable": "Эта возможность ({feature}) недоступна на вашем тарифе. Она входит в Pro.",
		"mw.private_only":        "Я работаю только в личных сообщениях.",
		"mw.rate_limited":        "Слишком много запросов. Подождите минуту и попробуйте снова.",
	})
	i18n.Register("en", map[string]string{
		"mw.btn_buy_pro":         "⭐ Get Pro",
		"mw.btn_open_hub":        "Open the hub",
		"mw.limit_exhausted":     "You've reached the limit: {feature} ({used} of {limit} used). Pro has higher limits.",
		"mw.limit_exhausted_any": "You've reached the limit: {feature}. Pro has higher limits.",
		"mw.feature_unavailable": "Your plan doesn't include this feature ({feature}). It comes with Pro.",
		"mw.private_only":        "I only work in private chats.",
		"mw.rate_limited":        "Too many requests. Wait a minute and try again.",
	})
}

// BuyProKeyboard — клавиатура с кнопкой «Купить Pro»: ведёт в бота-хаба через deep link с контекстом
// (`from_<этот бот>`, `plan_pro`). Если хаб ещё не зарегистрирован, возвращает nil: сообщение уходит без кнопки.
func (m *Middleware) BuyProKeyboard(ctx context.Context, lang string) *models.InlineKeyboardMarkup {
	url := m.HubLink(ctx, StartParams{From: m.cfg.BotCode, Plan: "pro"})
	if url == "" {
		return nil
	}
	return &models.InlineKeyboardMarkup{InlineKeyboard: [][]models.InlineKeyboardButton{{
		{Text: i18n.T(lang, "mw.btn_buy_pro"), URL: url},
	}}}
}

func extraInt(ae *apiclient.APIError, key string) (int64, bool) {
	switch v := ae.Extra[key].(type) {
	case float64:
		return int64(v), true
	case int64:
		return v, true
	}
	return 0, false
}

func extraString(ae *apiclient.APIError, key string) string {
	s, _ := ae.Extra[key].(string)
	return s
}

// LimitExhausted — текст и кнопка для ошибки `limit_exceeded`.
func (m *Middleware) LimitExhausted(ctx context.Context, lang string, ae *apiclient.APIError) (string, *models.InlineKeyboardMarkup) {
	feature := FeatureName(lang, extraString(ae, "feature"))
	text := i18n.T(lang, "mw.limit_exhausted_any", "feature", feature)
	if limit, ok := extraInt(ae, "limit"); ok {
		used, _ := extraInt(ae, "used")
		text = i18n.T(lang, "mw.limit_exhausted", "feature", feature, "used", fmt.Sprint(used), "limit", fmt.Sprint(limit))
	}
	return text, m.BuyProKeyboard(ctx, lang)
}

// FeatureUnavailable — текст и кнопка для ошибки `feature_disabled`.
func (m *Middleware) FeatureUnavailable(ctx context.Context, lang string, ae *apiclient.APIError) (string, *models.InlineKeyboardMarkup) {
	return i18n.T(lang, "mw.feature_unavailable", "feature", FeatureName(lang, extraString(ae, "feature"))), m.BuyProKeyboard(ctx, lang)
}

// Sender — то, что нужно для отправки сообщений (его реализует *bot.Bot).
type Sender interface {
	SendMessage(ctx context.Context, params *bot.SendMessageParams) (*models.Message, error)
}

// ReplyAPIError единообразно отвечает пользователю на типовые ошибки API: лимит исчерпан, фича недоступна на тарифе,
// слишком много запросов. Возвращает true, если ошибка обработана; остальные ошибки обработчик разбирает сам.
func (m *Middleware) ReplyAPIError(ctx context.Context, tg Sender, s *Session, err error) bool {
	ae, ok := apiclient.AsAPIError(err)
	if !ok || s == nil {
		return false
	}
	var text string
	var kb *models.InlineKeyboardMarkup
	switch ae.Code {
	case "limit_exceeded":
		text, kb = m.LimitExhausted(ctx, s.Lang, ae)
	case "feature_disabled":
		text, kb = m.FeatureUnavailable(ctx, s.Lang, ae)
	case "rate_limited":
		text = i18n.T(s.Lang, "mw.rate_limited")
	default:
		return false
	}
	params := &bot.SendMessageParams{ChatID: s.ChatID, Text: text}
	if kb != nil {
		params.ReplyMarkup = kb
	}
	if _, sendErr := tg.SendMessage(ctx, params); sendErr != nil {
		m.cfg.Log.Warn("send api-error reply failed", "request_id", s.RequestID, "err", sendErr)
	}
	return true
}
