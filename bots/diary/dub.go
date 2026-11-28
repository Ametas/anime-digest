package main

import (
	"context"
	"strings"
	"sync"
	"time"

	"github.com/go-telegram/bot"
	"github.com/redis/go-redis/v9"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/events"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// Подписка на выход русской озвучки: переключатель в карточке, список /dub, приём уведомлений. Сама функция включается флагом на стороне API
// (при выключенной API отвечает `not_found`, а карточка не предлагает подписку): бот ничего не знает о флаге и просто показывает ответ API.

const (
	topicDubReleased = "diary.dub_released"
	// sendGap — минимальный промежуток между уведомлениями: Telegram ограничивает отправку (около 30 сообщений в секунду на бота, раз в секунду в один чат).
	sendGap = 50 * time.Millisecond
)

// dubSender сглаживает отправку уведомлений до безопасной для Telegram скорости; общий на бота.
type dubSender struct {
	mu   sync.Mutex
	last time.Time
	gap  time.Duration
}

func (d *dubSender) wait(ctx context.Context) {
	d.mu.Lock()
	defer d.mu.Unlock()
	gap := d.gap
	if gap == 0 {
		gap = sendGap
	}
	if wait := gap - time.Since(d.last); wait > 0 {
		select {
		case <-time.After(wait):
		case <-ctx.Done():
		}
	}
	d.last = time.Now()
}

// setDub переключает подписку на целевое значение (повтор нажатия даёт то же состояние) и показывает обновлённую карточку.
func (b *Bot) setDub(ctx context.Context, s *botmw.Session, cur msgRef, id int64, on bool, back string) string {
	var err error
	if on {
		_, err = b.api.DubSubscribe(ctx, id)
	} else {
		err = b.api.DubUnsubscribe(ctx, id)
	}
	if err != nil {
		if ae, ok := apiclient.AsAPIError(err); ok {
			switch ae.Code {
			case "limit_exceeded", "feature_disabled":
				b.render(ctx, s, cur, b.limitView(ctx, s, ae, back))
				return ""
			case "conflict":
				return i18n.T(s.Lang, "diary.dub_cannot")
			case "not_found":
				return i18n.T(s.Lang, "diary.dub_off")
			}
		}
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	_ = b.store.SetDub(ctx, s.TelegramID, id, true, on)
	toast := i18n.T(s.Lang, "diary.dub_unsubscribed")
	if on {
		toast = i18n.T(s.Lang, "diary.dub_subscribed")
	}
	if msg := b.showCard(ctx, s, cur, id, back, cardOpts{}); msg != "" {
		return msg
	}
	return toast
}

// showDubList — мои подписки на озвучку; функция выключена — сообщение об этом.
func (b *Bot) showDubList(ctx context.Context, s *botmw.Session, cur msgRef) {
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	l, err := b.api.DubSubscriptions(ctx)
	if err != nil {
		if apiclient.IsCode(err, "not_found") {
			b.render(ctx, s, cur, dubOffView(s.Lang))
			return
		}
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, dubListView(s.Lang, l))
}

// dubData — данные события diary.dub_released.
type dubData struct {
	TitleID int64   `json:"title_id"`
	Name    string  `json:"name"`
	Episode float64 `json:"episode"`
	ChatID  int64   `json:"chat_id"`
	Lang    string  `json:"lang"`
}

// handleDomainEvent получает доменные события дневника (`events.diary`). Нужно только уведомление о выходе озвучки: остальные пропускаются.
// Доставка at-least-once: повторное событие распознаётся по event_id и второго сообщения не даёт.
func (b *Bot) handleDomainEvent(ctx context.Context, ev redisconsumer.Event) error {
	env, err := events.FromFields(ev.Fields)
	if err != nil || env.Topic != topicDubReleased {
		return nil
	}
	var d dubData
	if err := env.Decode(&d); err != nil || d.ChatID == 0 || d.TitleID == 0 {
		b.log.Warn("malformed dub event, dropped", "id", ev.ID)
		return nil // испорченное событие повторять бесполезно
	}
	if b.dedup != nil {
		first, derr := b.dedup.First(ctx, env.ID)
		if derr != nil {
			return derr
		}
		if !first {
			return nil
		}
	}
	lang := d.Lang
	if lang == "" {
		lang = "ru"
	}
	v := dubReleasedView(lang, d.Name, d.Episode, d.TitleID)
	b.dubs.wait(ctx)
	_, err = b.tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: d.ChatID, Text: v.Text, ReplyMarkup: spa.View(v).Markup()})
	if err != nil {
		if isBlocked(err) {
			b.log.Info("dub notification not delivered: the user blocked the bot", "id", ev.ID) // сообщение отброшено, повторять не нужно
			return nil
		}
		// временный сбой: событие останется в pending и придёт снова, поэтому отметку дедупликации снимаем
		if b.dedup != nil {
			_ = b.dedup.Forget(ctx, env.ID)
		}
		return err
	}
	return nil
}

func isBlocked(err error) bool {
	m := strings.ToLower(err.Error())
	return strings.Contains(m, "blocked") || strings.Contains(m, "forbidden") || strings.Contains(m, "chat not found") || strings.Contains(m, "deactivated")
}

// Dedup — запоминание обработанных событий: First true только для первого вхождения id, Forget снимает отметку (если отправка не удалась).
type Dedup interface {
	First(ctx context.Context, eventID string) (bool, error)
	Forget(ctx context.Context, eventID string) error
}

// redisDedup — Dedup на Redis (SET NX с TTL 7 суток, дольше, чем живёт повторная доставка).
type redisDedup struct {
	c      redis.Cmdable
	prefix string
}

func (d redisDedup) First(ctx context.Context, id string) (bool, error) {
	return d.c.SetNX(ctx, d.prefix+":"+id, 1, 7*24*time.Hour).Result()
}

func (d redisDedup) Forget(ctx context.Context, id string) error {
	return d.c.Del(ctx, d.prefix+":"+id).Err()
}
