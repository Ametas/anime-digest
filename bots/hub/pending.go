package main

import (
	"context"
	"encoding/json"
	"sync"

	"github.com/redis/go-redis/v9"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

// PendingPayment — успешный платёж, который не удалось записать в API (недоступен, таймаут). Telegram не пришлёт апдейт
// повторно, поэтому платёж сохраняется в Redis и повторяется фоном: запись в API идемпотентна по charge id.
type PendingPayment struct {
	UserID int64 `json:"user_id"`
	ChatID int64 `json:"chat_id"`
	// Lang — язык человека, чтобы ответить ему и после повтора; пусто у платежей, отложенных до появления поля.
	Lang     string                             `json:"lang,omitempty"`
	Attempts int                                `json:"attempts"`
	Req      apiclient.SuccessfulPaymentRequest `json:"req"`
}

type Pending interface {
	Push(ctx context.Context, p PendingPayment) error
	// Pop возвращает следующий платёж или nil, если очередь пуста.
	Pop(ctx context.Context) (*PendingPayment, error)
}

const pendingKey = "hub:pending_payments"

type redisPending struct{ c redis.Cmdable }

func (r redisPending) Push(ctx context.Context, p PendingPayment) error {
	raw, err := json.Marshal(p)
	if err != nil {
		return err
	}
	return r.c.RPush(ctx, pendingKey, raw).Err()
}

func (r redisPending) Pop(ctx context.Context) (*PendingPayment, error) {
	raw, err := r.c.LPop(ctx, pendingKey).Bytes()
	if err == redis.Nil {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	var p PendingPayment
	if err := json.Unmarshal(raw, &p); err != nil {
		return nil, err
	}
	return &p, nil
}

// memPending — в памяти, для тестов.
type memPending struct {
	mu    sync.Mutex
	items []PendingPayment
}

func (m *memPending) Push(_ context.Context, p PendingPayment) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.items = append(m.items, p)
	return nil
}

func (m *memPending) Pop(context.Context) (*PendingPayment, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if len(m.items) == 0 {
		return nil, nil
	}
	p := m.items[0]
	m.items = m.items[1:]
	return &p, nil
}

func (m *memPending) Len() int {
	m.mu.Lock()
	defer m.mu.Unlock()
	return len(m.items)
}
