package main

import (
	"context"
	"encoding/json"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/go-telegram/bot"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

const testToken = "123:test"

// fakeTelegram отдаёт один апдейт с командой /start и записывает отправленные сообщения.
type fakeTelegram struct {
	mu      sync.Mutex
	sent    []string
	updated bool
}

func (f *fakeTelegram) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	_ = r.ParseMultipartForm(1 << 20)
	w.Header().Set("Content-Type", "application/json")
	switch {
	case strings.HasSuffix(r.URL.Path, "/getUpdates"):
		f.mu.Lock()
		first := !f.updated
		f.updated = true
		f.mu.Unlock()
		if first {
			_, _ = io.WriteString(w, `{"ok":true,"result":[{"update_id":1,"message":{"message_id":1,
				"from":{"id":42,"is_bot":false,"first_name":"T"},"chat":{"id":42,"type":"private"},
				"date":1,"text":"/start","entities":[{"type":"bot_command","offset":0,"length":6}]}}]}`)
			return
		}
		time.Sleep(50 * time.Millisecond)
		_, _ = io.WriteString(w, `{"ok":true,"result":[]}`)
	case strings.HasSuffix(r.URL.Path, "/sendMessage"):
		f.mu.Lock()
		f.sent = append(f.sent, r.FormValue("text"))
		f.mu.Unlock()
		_ = json.NewEncoder(w).Encode(map[string]any{"ok": true, "result": map[string]any{
			"message_id": 2, "date": 1, "chat": map[string]any{"id": 42, "type": "private"}}})
	default:
		_, _ = io.WriteString(w, `{"ok":true,"result":true}`)
	}
}

func (f *fakeTelegram) messages() []string {
	f.mu.Lock()
	defer f.mu.Unlock()
	return append([]string(nil), f.sent...)
}

func runStart(t *testing.T, apiHandler http.HandlerFunc) []string {
	t.Helper()
	api := httptest.NewServer(apiHandler)
	defer api.Close()
	tgServer := &fakeTelegram{}
	tgHTTP := httptest.NewServer(tgServer)
	defer tgHTTP.Close()

	client, err := apiclient.New(api.URL, "svc-token")
	if err != nil {
		t.Fatal(err)
	}
	b := &Bot{api: client, log: slog.New(slog.NewTextHandler(io.Discard, nil))}
	tg, err := bot.New(testToken,
		bot.WithServerURL(tgHTTP.URL),
		bot.WithSkipGetMe(),
		bot.WithMessageTextHandler("start", bot.MatchTypeCommandStartOnly, b.handleStart),
	)
	if err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	go tg.Start(ctx)

	deadline := time.Now().Add(5 * time.Second)
	for time.Now().Before(deadline) {
		if msgs := tgServer.messages(); len(msgs) > 0 {
			return msgs
		}
		time.Sleep(20 * time.Millisecond)
	}
	t.Fatal("bot did not reply")
	return nil
}

func TestStartRepliesPongAndCallsAPI(t *testing.T) {
	var gotToken, gotUser, gotPath string
	msgs := runStart(t, func(w http.ResponseWriter, r *http.Request) {
		gotToken, gotUser, gotPath = r.Header.Get("X-Service-Token"), r.Header.Get("X-Telegram-Id"), r.URL.Path
		w.Header().Set("Content-Type", "application/json")
		_, _ = io.WriteString(w, `{"pong":true,"service":"test","user_id":1}`)
	})
	if msgs[0] != "pong" {
		t.Fatalf("reply = %q, want pong", msgs[0])
	}
	if gotPath != "/v1/ping" || gotToken != "svc-token" || gotUser != "42" {
		t.Fatalf("api call: path=%q token=%q user=%q", gotPath, gotToken, gotUser)
	}
}

func TestStartReportsAPIFailure(t *testing.T) {
	msgs := runStart(t, func(w http.ResponseWriter, _ *http.Request) {
		http.Error(w, `{"error":"boom"}`, http.StatusInternalServerError)
	})
	if msgs[0] == "pong" {
		t.Fatalf("must not reply pong when API fails, got %q", msgs[0])
	}
}
