package botmw

import (
	"context"
	"sync"
	"time"
)

const hubBotCode = "hub"

// links помнит ссылку на бота-хаба: её берём из реестра ботов (бот-хаб сам сообщает свой username при старте).
type links struct {
	api API
	ttl time.Duration

	mu      sync.Mutex
	url     string
	fetched time.Time
}

// HubURL возвращает `https://t.me/<хаб>` или пусто, если хаб ещё не зарегистрировался или реестр недоступен.
func (l *links) HubURL(ctx context.Context) string {
	l.mu.Lock()
	defer l.mu.Unlock()
	if l.url != "" && time.Since(l.fetched) < l.ttl {
		return l.url
	}
	// Пустой результат не кешируем надолго: хаб мог зарегистрироваться через минуту.
	if l.url == "" && !l.fetched.IsZero() && time.Since(l.fetched) < 30*time.Second {
		return ""
	}
	bots, err := l.api.Bots(ctx)
	l.fetched = time.Now()
	if err != nil {
		return l.url // устаревшая ссылка лучше, чем никакой
	}
	l.url = ""
	for _, b := range bots {
		if b.Code == hubBotCode && b.Url != nil {
			l.url = *b.Url
		}
	}
	return l.url
}

// HubURL — ссылка на бота-хаба для кнопок «Купить Pro» и «Открыть хаб».
func (m *Middleware) HubURL(ctx context.Context) string { return m.links.HubURL(ctx) }

// HubLink собирает ссылку на хаб с контекстом: откуда пришёл человек и какой тариф открыть.
func (m *Middleware) HubLink(ctx context.Context, p StartParams) string {
	base := m.HubURL(ctx)
	if base == "" {
		return ""
	}
	if payload := p.Encode(); payload != "" {
		return base + "?start=" + payload
	}
	return base
}
