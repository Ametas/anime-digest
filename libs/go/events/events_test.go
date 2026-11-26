package events

import (
	"context"
	"os"
	"testing"
	"time"

	"github.com/redis/go-redis/v9"
)

func TestFromFields(t *testing.T) {
	e, err := FromFields(map[string]string{
		"event_id": "abc", "v": "1", "topic": "subscription.activated", "ts": "2026-01-02T03:04:05.123456Z",
		"user_id": "42", "data": `{"plan":"pro"}`,
	})
	if err != nil {
		t.Fatal(err)
	}
	if e.ID != "abc" || e.V != 1 || e.Topic != "subscription.activated" || e.UserID == nil || *e.UserID != 42 {
		t.Fatalf("%+v", e)
	}
	if e.TS.Year() != 2026 {
		t.Errorf("ts = %v", e.TS)
	}
	var data struct{ Plan string }
	if err := e.Decode(&data); err != nil || data.Plan != "pro" {
		t.Errorf("data = %+v err = %v", data, err)
	}

	// системное событие без пользователя и мусор
	e, err = FromFields(map[string]string{"event_id": "x", "topic": "t.t", "user_id": "", "data": "{}"})
	if err != nil || e.UserID != nil {
		t.Errorf("e = %+v err = %v", e, err)
	}
	if _, err := FromFields(map[string]string{"topic": "t.t"}); err == nil {
		t.Error("событие без event_id должно отвергаться")
	}
}

// Интеграционный тест: нужен Redis (TEST_REDIS_URL), иначе пропускается.
func TestDeduperAcceptsAnEventOnlyOnce(t *testing.T) {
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

	ctx := context.Background()
	prefix := "dedup-test-" + time.Now().Format("150405.000000")
	a := Deduper{Client: client, Prefix: prefix + ":a", TTL: time.Minute}
	b := Deduper{Client: client, Prefix: prefix + ":b", TTL: time.Minute}

	first, err := a.First(ctx, "evt-1")
	if err != nil || !first {
		t.Fatalf("первое вхождение: %v %v", first, err)
	}
	if again, _ := a.First(ctx, "evt-1"); again {
		t.Error("повторная доставка не должна обрабатываться")
	}
	if other, _ := a.First(ctx, "evt-2"); !other {
		t.Error("другое событие должно проходить")
	}
	if cross, _ := b.First(ctx, "evt-1"); !cross {
		t.Error("у разных консьюмеров дедупликация независима")
	}
}
