package botmw

import (
	"context"
	"strings"
	"sync"
	"time"
)

const hubBotCode = "hub"

// links помнит ссылку на бота-хаба: её берём из реестра ботов (бот-хаб сам сообщает свой username при старте).
type links struct {
	api API
	ttl time.Duration

	mu      sync.Mutex
	hub     hubLinks
	fetched time.Time
}

// hubLinks — ссылка на хаб (`https://t.me/<хаб>`) и на его миниапп; пусто, если хаб не зарегистрировался или миниапп не включён.
type hubLinks struct{ url, app string }

func (l *links) get(ctx context.Context) hubLinks {
	l.mu.Lock()
	defer l.mu.Unlock()
	if l.hub.url != "" && time.Since(l.fetched) < l.ttl {
		return l.hub
	}
	// Пустой результат не кешируем надолго: хаб мог зарегистрироваться через минуту.
	if l.hub.url == "" && !l.fetched.IsZero() && time.Since(l.fetched) < 30*time.Second {
		return l.hub
	}
	bots, err := l.api.Bots(ctx)
	l.fetched = time.Now()
	if err != nil {
		return l.hub // устаревшая ссылка лучше, чем никакой
	}
	l.hub = hubLinks{}
	for _, b := range bots {
		if b.Code == hubBotCode && b.Url != nil {
			l.hub.url = *b.Url
			if b.AppUrl != nil {
				l.hub.app = *b.AppUrl
			}
		}
	}
	return l.hub
}

// HubURL — ссылка на бота-хаба для кнопок «Купить Pro» и «Открыть хаб».
func (m *Middleware) HubURL(ctx context.Context) string { return m.links.get(ctx).url }

// AppLink — ссылка, открывающая экран миниаппа (docs/miniapp.md): `home`, `diary`, `anime-5`. extra — дополнение к ссылке: `d17` —
// номер уведомления, `inv-<код>` — приглашение. Пусто, если миниапп не включён.
func (m *Middleware) AppLink(ctx context.Context, screen string, extra ...string) string {
	app := m.links.get(ctx).app
	if app == "" {
		return ""
	}
	return strings.Join(append([]string{app + "=" + screen, "bot-" + m.cfg.BotCode}, extra...), "_")
}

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
