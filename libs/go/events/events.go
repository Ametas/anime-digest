// Package events — разбор доменных событий хаба из Redis Streams и дедупликация.
//
// Воркер публикует outbox в стримы по доменам (`events.hub`, `events.billing`) минимум один раз (at-least-once):
// после сбоя одно событие может прийти дважды с тем же `event_id`. Консьюмер обязан дедуплицировать по нему (Deduper).
package events

import (
	"context"
	"encoding/json"
	"fmt"
	"strconv"
	"time"

	"github.com/redis/go-redis/v9"
)

// Envelope — единый конверт события.
type Envelope struct {
	ID     string          // event_id: не меняется при повторной публикации
	V      int             // версия схемы конверта
	Topic  string          // например subscription.activated
	TS     time.Time       // время записи события в БД
	UserID *int64          // внутренний id пользователя; у системных событий пусто
	Data   json.RawMessage // payload темы
}

// FromFields собирает конверт из полей записи стрима.
func FromFields(f map[string]string) (Envelope, error) {
	e := Envelope{ID: f["event_id"], Topic: f["topic"], Data: json.RawMessage(f["data"])}
	if e.ID == "" || e.Topic == "" {
		return e, fmt.Errorf("event without event_id/topic: %v", f)
	}
	e.V, _ = strconv.Atoi(f["v"])
	if ts, err := time.Parse(time.RFC3339Nano, f["ts"]); err == nil {
		e.TS = ts
	}
	if f["user_id"] != "" {
		if id, err := strconv.ParseInt(f["user_id"], 10, 64); err == nil {
			e.UserID = &id
		}
	}
	return e, nil
}

// Decode разбирает Data в структуру темы.
func (e Envelope) Decode(v any) error { return json.Unmarshal(e.Data, v) }

// Deduper запоминает обработанные события (SET NX с TTL): First возвращает true только для первого вхождения id.
// Ключ включает имя консьюмера, поэтому разные боты не мешают друг другу.
type Deduper struct {
	Client redis.Cmdable
	Prefix string        // например "dedup:diary"
	TTL    time.Duration // по умолчанию 7 суток: дольше, чем живёт повторная доставка
}

func (d Deduper) First(ctx context.Context, eventID string) (bool, error) {
	ttl := d.TTL
	if ttl == 0 {
		ttl = 7 * 24 * time.Hour
	}
	return d.Client.SetNX(ctx, d.Prefix+":"+eventID, 1, ttl).Result()
}
