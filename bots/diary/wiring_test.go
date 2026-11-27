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

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/botmw"
)

// Настоящий bot.Bot с теми же опциями и middleware, что в проде; Telegram — локальный HTTP-сервер.
type tgServer struct {
	mu    sync.Mutex
	calls []string
	texts []string
}

func newTGServer(t *testing.T) (*tgServer, *httptest.Server) {
	s := &tgServer{}
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		method := r.URL.Path[strings.LastIndex(r.URL.Path, "/")+1:]
		s.mu.Lock()
		s.calls = append(s.calls, method)
		if strings.HasPrefix(r.Header.Get("Content-Type"), "multipart/") && r.ParseMultipartForm(1<<20) == nil {
			if v := r.MultipartForm.Value["text"]; len(v) > 0 {
				s.texts = append(s.texts, v[0])
			}
		} else {
			raw, _ := io.ReadAll(r.Body)
			var m map[string]any
			if json.Unmarshal(raw, &m) == nil {
				if tx, ok := m["text"].(string); ok {
					s.texts = append(s.texts, tx)
				}
			}
		}
		s.mu.Unlock()
		var result any = true
		if method == "sendMessage" || method == "editMessageText" {
			result = map[string]any{"message_id": 1, "date": 0, "chat": map[string]any{"id": 1, "type": "private"}}
		}
		_ = json.NewEncoder(w).Encode(map[string]any{"ok": true, "result": result})
	}))
	t.Cleanup(srv.Close)
	return s, srv
}

func TestWiredStartGoesThroughTheMiddlewareAndShowsTheMenu(t *testing.T) {
	tgs, srv := newTGServer(t)
	api := newTestBot().api
	log := slog.New(slog.NewTextHandler(io.Discard, nil))
	b := &Bot{api: api, store: newMemStore(), log: log, mw: botmw.New(botmw.Config{API: api, BotCode: "diary", Log: log})}
	tg, err := bot.New("123:TEST", b.options(bot.WithServerURL(srv.URL), bot.WithNotAsyncHandlers())...)
	if err != nil {
		t.Fatal(err)
	}
	b.tg = tg

	tg.ProcessUpdate(context.Background(), &models.Update{ID: 1, Message: &models.Message{
		ID: 1, Text: "/start", From: &models.User{ID: testUser, LanguageCode: "ru"},
		Chat:     models.Chat{ID: testUser, Type: models.ChatTypePrivate},
		Entities: []models.MessageEntity{{Type: models.MessageEntityTypeBotCommand, Offset: 0, Length: 6}},
	}})

	tgs.mu.Lock()
	defer tgs.mu.Unlock()
	// команда пользователя убирается, меню приходит единственным живым сообщением
	if len(tgs.calls) != 2 || tgs.calls[0] != "deleteMessage" || tgs.calls[1] != "sendMessage" {
		t.Fatalf("вызовы Telegram: %v", tgs.calls)
	}
	if !strings.Contains(tgs.texts[0], "Дневник просмотра") {
		t.Errorf("меню: %q", tgs.texts)
	}
	if api.called("DiarySummary") != 1 {
		t.Errorf("сводка для меню: %v", api.calls)
	}
}

func TestOptionsAskTelegramOnlyForTheUpdatesTheBotUses(t *testing.T) {
	// Бот работает с сообщениями, кнопками и блокировкой; лишние типы апдейтов не запрашиваем.
	want := map[string]bool{"message": true, "callback_query": true, "my_chat_member": true}
	for _, u := range botmw.AllowedUpdates {
		if !want[u] {
			t.Errorf("лишний тип апдейта %q", u)
		}
	}
}
