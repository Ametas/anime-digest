package botmw

import (
	"context"
	"errors"
	"strings"
	"testing"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

type sentMessages struct{ msgs []*bot.SendMessageParams }

func (s *sentMessages) SendMessage(_ context.Context, p *bot.SendMessageParams) (*models.Message, error) {
	s.msgs = append(s.msgs, p)
	return &models.Message{}, nil
}

func hubAPI() *fakeAPI {
	url := "https://t.me/anime_hub_bot"
	return &fakeAPI{bots: []apiclient.BotInfo{{Code: "hub", Url: &url}}}
}

func TestLimitExhaustedShowsUsageAndAButtonToTheHubWithContext(t *testing.T) {
	mw := newMW(hubAPI())
	tg := &sentMessages{}
	sess := &Session{ChatID: 55, Lang: "ru"}
	err := &apiclient.APIError{Status: 429, Code: "limit_exceeded", Extra: map[string]any{"feature": "diary.max_entries", "limit": float64(10), "used": float64(10)}}

	if !mw.ReplyAPIError(context.Background(), tg, sess, err) {
		t.Fatal("limit_exceeded должен обрабатываться")
	}
	m := tg.msgs[0]
	if m.ChatID != int64(55) || !strings.Contains(m.Text, "diary.max_entries") || !strings.Contains(m.Text, "10 из 10") {
		t.Errorf("текст: %q", m.Text)
	}
	kb := m.ReplyMarkup.(*models.InlineKeyboardMarkup)
	btn := kb.InlineKeyboard[0][0]
	if btn.URL != "https://t.me/anime_hub_bot?start=from_diary-plan_pro" || !strings.Contains(btn.Text, "Купить Pro") {
		t.Errorf("кнопка: %+v", btn)
	}
}

func TestFeatureUnavailableAndRateLimitedAndOtherErrors(t *testing.T) {
	mw := newMW(hubAPI())
	tg := &sentMessages{}
	sess := &Session{ChatID: 1, Lang: "ru"}
	ctx := context.Background()

	disabled := &apiclient.APIError{Status: 403, Code: "feature_disabled", Extra: map[string]any{"feature": "diary.import"}}
	if !mw.ReplyAPIError(ctx, tg, sess, disabled) || !strings.Contains(tg.msgs[0].Text, "недоступна на вашем тарифе") || tg.msgs[0].ReplyMarkup == nil {
		t.Errorf("feature_disabled: %+v", tg.msgs)
	}
	limited := &apiclient.APIError{Status: 429, Code: "rate_limited"}
	if !mw.ReplyAPIError(ctx, tg, sess, limited) || tg.msgs[1].ReplyMarkup != nil && tg.msgs[1].ReplyMarkup.(*models.InlineKeyboardMarkup) != nil {
		t.Errorf("rate_limited: %+v", tg.msgs[1])
	}
	// чужие ошибки не обрабатываются и ничего не отправляют
	for _, err := range []error{&apiclient.APIError{Code: "internal"}, errors.New("network"), nil} {
		if mw.ReplyAPIError(ctx, tg, sess, err) {
			t.Errorf("не должна обрабатываться: %v", err)
		}
	}
	if len(tg.msgs) != 2 {
		t.Errorf("отправлено лишнее: %d", len(tg.msgs))
	}
}

func TestMessagesGoOutWithoutAButtonWhileTheHubIsUnregistered(t *testing.T) {
	mw := newMW(&fakeAPI{bots: []apiclient.BotInfo{{Code: "hub"}}}) // username неизвестен
	tg := &sentMessages{}
	err := &apiclient.APIError{Status: 429, Code: "limit_exceeded", Extra: map[string]any{"feature": "x.y"}}
	if !mw.ReplyAPIError(context.Background(), tg, &Session{ChatID: 1, Lang: "ru"}, err) {
		t.Fatal("ошибка должна быть обработана")
	}
	if tg.msgs[0].ReplyMarkup != nil {
		t.Errorf("кнопки быть не должно: %+v", tg.msgs[0].ReplyMarkup)
	}
	if !strings.Contains(tg.msgs[0].Text, "Лимит исчерпан: x.y") {
		t.Errorf("текст без чисел: %q", tg.msgs[0].Text)
	}
}
