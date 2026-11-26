package redisconsumer

import (
	"context"
	"io"
	"log/slog"
	"os"
	"testing"
	"time"

	"github.com/redis/go-redis/v9"
)

// Интеграционный тест: нужен Redis. Задайте TEST_REDIS_URL, иначе тест пропускается.
func TestConsumerDeliversOnlyTargetedEvents(t *testing.T) {
	url := os.Getenv("TEST_REDIS_URL")
	if url == "" {
		t.Skip("TEST_REDIS_URL is not set")
	}
	opts, err := redis.ParseURL(url)
	if err != nil {
		t.Fatal(err)
	}
	client := redis.NewClient(opts)
	defer client.Close()

	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	stream := "test-events-" + time.Now().Format("150405.000000")
	defer client.Del(context.Background(), stream)

	got := make(chan Event, 4)
	c := &Consumer{
		Client: client, Stream: stream, Bot: "announcer", Name: "test",
		Log:     slog.New(slog.NewTextHandler(io.Discard, nil)),
		Block:   200 * time.Millisecond,
		Handler: func(_ context.Context, ev Event) error { got <- ev; return nil },
	}
	if err := c.Ensure(ctx); err != nil {
		t.Fatal(err)
	}
	if err := c.Ensure(ctx); err != nil { // повторный вызов не должен падать на BUSYGROUP
		t.Fatal(err)
	}
	go func() { _ = c.Run(ctx) }()

	add := func(target string) {
		client.XAdd(ctx, &redis.XAddArgs{Stream: stream, Values: map[string]any{"target": target, "type": "test.ping", "payload": "{}"}})
	}
	add("subs")
	add("announcer")

	select {
	case ev := <-got:
		if ev.Target != "announcer" || ev.Type != "test.ping" {
			t.Fatalf("unexpected event %+v", ev)
		}
	case <-ctx.Done():
		t.Fatal("event was not delivered")
	}
	select {
	case ev := <-got:
		t.Fatalf("event for another bot delivered: %+v", ev)
	case <-time.After(500 * time.Millisecond):
	}
	// Всё подтверждено: pending пуст.
	time.Sleep(200 * time.Millisecond)
	pending, err := client.XPending(ctx, stream, Group("announcer")).Result()
	if err != nil || pending.Count != 0 {
		t.Fatalf("pending=%v err=%v", pending, err)
	}
}
