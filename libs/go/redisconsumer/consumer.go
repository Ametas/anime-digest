// Package redisconsumer — потребление событий API из Redis Streams.
//
// Все боты читают один stream, у каждого своя consumer group (`bot-<name>`), поэтому каждый
// бот получает каждое событие. Событие адресовано полем target: бот обрабатывает его, только
// если target равен имени бота или `*`; остальные подтверждаются без обработки.
package redisconsumer

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"strings"
	"time"

	"github.com/redis/go-redis/v9"
)

// Event — событие из stream.
type Event struct {
	ID      string
	Target  string
	Type    string
	Payload string            // JSON
	Fields  map[string]string // все поля записи (для доменных событий хаба: event_id, topic, data...)
}

// Handler обрабатывает событие. Ошибка → событие остаётся в pending и будет прочитано заново.
type Handler func(ctx context.Context, ev Event) error

// Consumer читает stream в рамках группы бота.
type Consumer struct {
	Client   redis.UniversalClient
	Stream   string
	Bot      string // имя бота, например "announcer"
	Name     string // имя consumer внутри группы (hostname)
	Handler  Handler
	Log      *slog.Logger
	Block    time.Duration
	BatchLen int64
	// Broadcast: доменный стрим (events.hub, events.billing): записи без адресата, обрабатываются все.
	// Дедупликация по event_id — на стороне обработчика (пакет events).
	Broadcast bool
}

// Group — имя consumer group бота.
func Group(bot string) string { return "bot-" + bot }

// Ensure создаёт stream и группу, если их нет. Новая группа видит только новые события.
func (c *Consumer) Ensure(ctx context.Context) error {
	err := c.Client.XGroupCreateMkStream(ctx, c.Stream, Group(c.Bot), "$").Err()
	if err != nil && !strings.HasPrefix(err.Error(), "BUSYGROUP") {
		return fmt.Errorf("create consumer group: %w", err)
	}
	return nil
}

// Run читает события до отмены ctx. Сначала доедает свои pending-события, затем ждёт новые.
func (c *Consumer) Run(ctx context.Context) error {
	if c.Block == 0 {
		c.Block = time.Second // go-redis не прерывает BLOCK по ctx: так остановка бота занимает не больше секунды
	}
	if c.BatchLen == 0 {
		c.BatchLen = 10
	}
	pendingDone := false
	for ctx.Err() == nil {
		id := ">"
		if !pendingDone {
			id = "0"
		}
		res, err := c.Client.XReadGroup(ctx, &redis.XReadGroupArgs{
			Group:    Group(c.Bot),
			Consumer: c.Name,
			Streams:  []string{c.Stream, id},
			Count:    c.BatchLen,
			Block:    c.Block,
		}).Result()
		switch {
		case errors.Is(err, redis.Nil):
			pendingDone = true
			continue
		case err != nil:
			if ctx.Err() != nil {
				return nil
			}
			c.Log.Error("read stream", "err", err)
			select {
			case <-time.After(time.Second):
			case <-ctx.Done():
			}
			continue
		}
		for _, s := range res {
			for _, m := range s.Messages {
				c.handle(ctx, m)
			}
		}
		// Pending читаем один проход (после рестарта); упавшие события ждут следующего рестарта.
		pendingDone = true
	}
	return nil
}

func (c *Consumer) handle(ctx context.Context, m redis.XMessage) {
	fields := make(map[string]string, len(m.Values))
	for k, v := range m.Values {
		fields[k] = str(v)
	}
	ev := Event{
		ID:      m.ID,
		Target:  str(m.Values["target"]),
		Type:    str(m.Values["type"]),
		Payload: str(m.Values["payload"]),
		Fields:  fields,
	}
	if c.Broadcast || ev.Target == c.Bot || ev.Target == "*" {
		if err := c.Handler(ctx, ev); err != nil {
			c.Log.Error("handle event", "id", ev.ID, "type", ev.Type, "err", err)
			return // без ack: останется в pending
		}
	}
	if err := c.Client.XAck(ctx, c.Stream, Group(c.Bot), m.ID).Err(); err != nil {
		c.Log.Error("ack event", "id", ev.ID, "err", err)
	}
}

func str(v any) string {
	s, _ := v.(string)
	return s
}
