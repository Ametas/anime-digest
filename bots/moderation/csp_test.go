package main

import (
	"context"
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

func cspEvent(data string) redisconsumer.Event {
	return redisconsumer.Event{ID: "2-0", Fields: map[string]string{"event_id": "c1", "topic": topicCSPViolation, "v": "1", "data": data}}
}

func TestACSPViolationIsPostedToTheModerationTopicWithoutButtons(t *testing.T) {
	h := newHarness(t, modChat)
	data := `{"directive":"script-src-elem","blocked":"inline","section":"/anime","source":"","sample":"alert(1)"}`
	if err := h.b.handleDomainEvent(context.Background(), cspEvent(data)); err != nil {
		t.Fatal(err)
	}
	sent := h.tg.of("sendMessage")
	if len(sent) != 1 || sent[0].Form["message_thread_id"] != "101" {
		t.Fatalf("сообщение должно уйти в топик модерации: %+v", sent)
	}
	text := sent[0].Form["text"]
	for _, want := range []string{"script-src-elem", "inline", "/anime", `"alert(1)"`} {
		if !strings.Contains(text, want) {
			t.Errorf("в сообщении нет %q: %q", want, text)
		}
	}
	if strings.Contains(text, "Источник:") {
		t.Errorf("пустой источник не показываем: %q", text)
	}
	if sent[0].Form["reply_markup"] != "" {
		t.Errorf("кнопок у отчёта нет: %s", sent[0].Form["reply_markup"])
	}
}

func TestABrokenCSPEventIsDroppedAndAMissingChatWaits(t *testing.T) {
	h := newHarness(t, modChat)
	if err := h.b.handleDomainEvent(context.Background(), cspEvent(`{"directive":""}`)); err != nil {
		t.Fatalf("испорченное событие отбрасывается без ошибки: %v", err)
	}
	if n := len(h.tg.of("sendMessage")); n != 0 {
		t.Fatalf("по испорченному событию ничего не отправляем: %d", n)
	}
	h = newHarness(t, 0)
	if err := h.b.handleDomainEvent(context.Background(), cspEvent(`{"directive":"frame-src","blocked":"https://evil.example","section":"/"}`)); err == nil {
		t.Fatal("без чата событие должно остаться в очереди (ошибка)")
	}
}
