package main

import (
	"encoding/json"
	"fmt"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"
)

func editorialPair(t *testing.T, api, telegram http.HandlerFunc) (digestTransport, *bot.Bot) {
	t.Helper()
	srv := httptest.NewServer(api)
	t.Cleanup(srv.Close)
	fake := httptest.NewServer(telegram)
	t.Cleanup(fake.Close)
	hub, err := apiclient.NewHub(srv.URL, "editorial")
	if err != nil {
		t.Fatal(err)
	}
	tg, err := bot.New(testToken, bot.WithSkipGetMe(), bot.WithServerURL(fake.URL))
	if err != nil {
		t.Fatal(err)
	}
	return digestTransport{chat: -7, channel: -8, api: hub, log: slog.Default()}, tg
}

func TestEditorialPublishTimeoutAcknowledgedOnce(t *testing.T) {
	var sends, polls, acks atomic.Int32
	d, tg := editorialPair(t, func(w http.ResponseWriter, r *http.Request) {
		var q apiclient.EditorialRequest
		if json.NewDecoder(r.Body).Decode(&q) != nil || r.URL.Path != "/v1/channel/editorial" || q.Channel != -8 || r.Header.Get("X-Service-Token") != "editorial" {
			t.Error("wrong request")
		}
		w.Header().Set("Content-Type", "application/json")
		if q.Action == "poll" {
			if polls.Add(1) == 1 {
				fmt.Fprint(w, `{"accepted":true,"task":{"id":12,"revision":3,"state":"publishing","markdown":"![](tg://photo?id=cover)","cover_base64":"YWJj"}}`)
				return
			}
		} else {
			if q.Id != 12 || q.Revision != 3 || q.Action != "publishing" || q.MessageId != 0 {
				t.Errorf("bad ack %+v", q)
			}
			acks.Add(1)
		}
		fmt.Fprint(w, `{"accepted":true}`)
	}, func(w http.ResponseWriter, r *http.Request) {
		sends.Add(1)
		if !strings.HasSuffix(r.URL.Path, "/sendRichMessage") || r.FormValue("chat_id") != "-8" || r.FormValue("reply_markup") != "" || !strings.Contains(r.FormValue("rich_message"), "tg://photo?id=cover") {
			t.Error("invalid channel message")
		}
		http.Error(w, "gateway timeout", http.StatusGatewayTimeout)
	})
	if err := d.drainEditorial(t.Context(), tg); err != nil {
		t.Fatal(err)
	}
	if sends.Load() != 1 || acks.Load() != 1 || polls.Load() != 2 {
		t.Fatal("unexpected repeat")
	}
}

func TestEditorialOnlyModeratorReplyToOurPreview(t *testing.T) {
	var actions atomic.Int32
	d, tg := editorialPair(t, func(w http.ResponseWriter, r *http.Request) {
		var q apiclient.EditorialRequest
		if json.NewDecoder(r.Body).Decode(&q) != nil || q.Actor != 55 || q.MessageId != 49 || q.Channel != -8 || q.Id != 12 || q.Revision != 2 || q.Action != "rewrite" || q.Note != "Без пафоса" {
			t.Errorf("wrong action %+v", q)
		}
		actions.Add(1)
		w.Header().Set("Content-Type", "application/json")
		fmt.Fprint(w, `{"accepted":true}`)
	}, func(w http.ResponseWriter, r *http.Request) {
		if strings.HasSuffix(r.URL.Path, "/getChatMember") {
			status := "member"
			if r.FormValue("user_id") == "55" {
				status = "administrator"
			}
			fmt.Fprintf(w, `{"ok":true,"result":{"status":"%s"}}`, status)
			return
		}
		fmt.Fprint(w, `{"ok":true,"result":{"message_id":50}}`)
	})
	kb := controls(12, 2, false)
	for _, c := range []struct{ chat, who, author int64 }{{-7, 54, 123}, {-6, 55, 123}, {-7, 55, 124}, {-7, 55, 123}} {
		message := &models.Message{Chat: models.Chat{ID: c.chat}, From: &models.User{ID: c.who}, Text: "Без пафоса",
			ReplyToMessage: &models.Message{ID: 49, Chat: models.Chat{ID: -7}, From: &models.User{ID: c.author, IsBot: true}, ReplyMarkup: &kb}}
		d.editorialNote(t.Context(), tg, &models.Update{Message: message})
	}
	if actions.Load() != 1 {
		t.Fatalf("expected one authorized action, got %d", actions.Load())
	}
	for _, data := range []string{"ed:publish:0:1", "ed:publish:1:-1", "ed:publish:1:2147483648", "ed:poll:1:1", "ed:publish:5:2:1", "morning:approve:2"} {
		if _, ok := parseEditorial(data); ok {
			t.Errorf("accepted %q", data)
		}
	}
}
