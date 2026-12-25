package main

import (
	"context"
	"fmt"
	"sync"
	"time"

	"github.com/redis/go-redis/v9"
)

// State хранит короткоживущее состояние диалога («жду от пользователя название часового пояса»).
// Лежит в Redis, а не в памяти процесса: переживает рестарт бота.
type State interface {
	Set(ctx context.Context, userID int64, value string, ttl time.Duration) error
	Get(ctx context.Context, userID int64) (string, error)
	Clear(ctx context.Context, userID int64) error
}

const (
	stateAwaitTZ    = "tz"
	stateSupport    = "support"     // сообщения уходят в поддержку
	stateSupportPay = "support:pay" // то же, вопрос об оплате
)

const stateTTL = 10 * time.Minute

type redisState struct{ c redis.Cmdable }

func (r redisState) key(id int64) string { return fmt.Sprintf("hub:state:%d", id) }

func (r redisState) Set(ctx context.Context, id int64, v string, ttl time.Duration) error {
	return r.c.Set(ctx, r.key(id), v, ttl).Err()
}

func (r redisState) Get(ctx context.Context, id int64) (string, error) {
	v, err := r.c.Get(ctx, r.key(id)).Result()
	if err == redis.Nil {
		return "", nil
	}
	return v, err
}

func (r redisState) Clear(ctx context.Context, id int64) error { return r.c.Del(ctx, r.key(id)).Err() }

// memState — в памяти, для тестов.
type memState struct {
	mu sync.Mutex
	m  map[int64]string
}

func (s *memState) Set(_ context.Context, id int64, v string, _ time.Duration) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.m == nil {
		s.m = map[int64]string{}
	}
	s.m[id] = v
	return nil
}

func (s *memState) Get(_ context.Context, id int64) (string, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.m[id], nil
}

func (s *memState) Clear(_ context.Context, id int64) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	delete(s.m, id)
	return nil
}
