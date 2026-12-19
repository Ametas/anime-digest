package main

import (
	"context"
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

const confirmID = "abcdefghijklmnopqrstuvwx"

func pendingConfirm() *apiclient.Confirmation {
	return &apiclient.Confirmation{Id: confirmID, Action: apiclient.LogoutAll, Decision: apiclient.Pending, Ip: "203.0.113.9", Device: "Chrome, Windows", ExpiresIn: 280}
}

func TestADeepLinkShowsTheConfirmationWithItsActionAndDevice(t *testing.T) {
	h := newTestHub()
	h.api.confirm = pendingConfirm()
	s := h.session()
	s.IsStart = true
	s.Start = botmw.StartParams{Confirm: confirmID}
	h.dispatch(h.ctxFor(s), msgUpdate("/start cf_"+confirmID, testUser))

	text := h.tg.lastText()
	for _, want := range []string{"Выйти на всех устройствах", "203.0.113.9", "Chrome, Windows"} {
		if !strings.Contains(text, want) {
			t.Errorf("в запросе нет %q: %q", want, text)
		}
	}
	for _, data := range []string{"cf:y:" + confirmID, "cf:n:" + confirmID} {
		if !hasButton(h.tg.lastMarkup(), data) {
			t.Errorf("нет кнопки %s", data)
		}
	}
}

func TestPressingConfirmAsksTheAPIAndShowsTheResult(t *testing.T) {
	h := newTestHub()
	h.api.confirm = pendingConfirm()
	h.dispatch(h.ctx(), cbUpdate("cf:y:"+confirmID, 41))
	if len(h.api.decisions) != 1 || h.api.decisions[0] != confirmID+":true" {
		t.Fatalf("решение: %v", h.api.decisions)
	}
	if !strings.Contains(h.tg.lastText(), "Подтверждено") || hasButton(h.tg.lastMarkup(), "cf:y:"+confirmID) {
		t.Errorf("после подтверждения кнопок нет, текст об успехе: %q", h.tg.lastText())
	}

	h = newTestHub()
	h.api.confirm = pendingConfirm()
	h.dispatch(h.ctx(), cbUpdate("cf:n:"+confirmID, 41))
	if h.api.decisions[0] != confirmID+":false" || !strings.Contains(h.tg.lastText(), "Отклонено") {
		t.Errorf("отказ: %v %q", h.api.decisions, h.tg.lastText())
	}
}

func TestAnExpiredOrForeignConfirmationSaysItIsGone(t *testing.T) {
	h := newTestHub()
	h.api.confirmErr = problem("not_found")
	h.dispatch(h.ctx(), cbUpdate("cf:y:"+confirmID, 41))
	if !strings.Contains(h.tg.lastText(), "устарел") {
		t.Errorf("текст: %q", h.tg.lastText())
	}
	// мусорная кнопка не доходит до API
	h = newTestHub()
	h.dispatch(h.ctx(), cbUpdate("cf:x", 41))
	if len(h.api.decisions) != 0 {
		t.Errorf("кнопка без кода не вызывает API: %v", h.api.decisions)
	}
}

func TestAConfirmRequestEventIsPushedToTheChat(t *testing.T) {
	h := newTestHub()
	data := `{"id":"` + confirmID + `","action":"admin_session","ip":"198.51.100.4","device":"Firefox, Linux","chat_id":777,"lang":"ru"}`
	ev := redisconsumer.Event{ID: "1-0", Fields: map[string]string{"event_id": "e1", "topic": topicConfirmRequest, "v": "1", "data": data}}
	if err := h.handleDomainEvent(context.Background(), ev); err != nil {
		t.Fatal(err)
	}
	if len(h.tg.sent) != 1 || h.tg.sent[0].ChatID != int64(777) {
		t.Fatalf("сообщение в чат 777: %+v", h.tg.sent)
	}
	if !strings.Contains(h.tg.sent[0].Text, "Открыть админку сайта") || !hasButton(h.tg.lastMarkup(), "cf:y:"+confirmID) {
		t.Errorf("запрос: %q", h.tg.sent[0].Text)
	}
	// другие события стрима и испорченные — пропускаются
	other := redisconsumer.Event{ID: "2-0", Fields: map[string]string{"event_id": "e2", "topic": "user.created", "v": "1", "data": `{}`}}
	broken := redisconsumer.Event{ID: "3-0", Fields: map[string]string{"event_id": "e3", "topic": topicConfirmRequest, "v": "1", "data": `{"id":""}`}}
	for _, e := range []redisconsumer.Event{other, broken} {
		if err := h.handleDomainEvent(context.Background(), e); err != nil {
			t.Fatal(err)
		}
	}
	if len(h.tg.sent) != 1 {
		t.Errorf("лишние сообщения: %d", len(h.tg.sent))
	}
}
