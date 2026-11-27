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

	"github.com/ametas/anime-digest/libs/go/apiclient"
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
			if v := r.MultipartForm.Value["rich_message"]; len(v) > 0 {
				var rm struct {
					HTML string `json:"html"`
				}
				_ = json.Unmarshal([]byte(v[0]), &rm)
				s.texts = append(s.texts, rm.HTML)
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
		if method == "sendMessage" || method == "editMessageText" || method == "sendRichMessage" {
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
	if len(tgs.calls) != 2 || tgs.calls[0] != "deleteMessage" || tgs.calls[1] != "sendRichMessage" {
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

// rawServer записывает тела JSON-запросов к Telegram: проверяем то, что реально уходит по сети от настоящей библиотеки.
type rawServer struct {
	mu     sync.Mutex
	calls  []string
	bodies []map[string]any
}

func newRawServer(t *testing.T) (*rawServer, *httptest.Server) {
	s := &rawServer{}
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		method := r.URL.Path[strings.LastIndex(r.URL.Path, "/")+1:]
		m := map[string]any{}
		if strings.HasPrefix(r.Header.Get("Content-Type"), "multipart/") {
			// библиотека шлёт формой; структурные поля (rich_message, reply_markup) в ней — JSON-строки
			if r.ParseMultipartForm(1<<20) == nil {
				for k, v := range r.MultipartForm.Value {
					var parsed any
					if json.Unmarshal([]byte(v[0]), &parsed) == nil {
						m[k] = parsed
					} else {
						m[k] = v[0]
					}
				}
			}
		} else {
			raw, _ := io.ReadAll(r.Body)
			_ = json.Unmarshal(raw, &m)
		}
		s.mu.Lock()
		s.calls = append(s.calls, method)
		s.bodies = append(s.bodies, m)
		s.mu.Unlock()
		var result any = true
		if method == "sendRichMessage" || method == "editMessageText" {
			result = map[string]any{"message_id": 77, "date": 0, "chat": map[string]any{"id": 1, "type": "private"}, "rich_message": map[string]any{"blocks": []any{}}}
		}
		_ = json.NewEncoder(w).Encode(map[string]any{"ok": true, "result": result})
	}))
	t.Cleanup(srv.Close)
	return s, srv
}

func TestWiredRichCardIsEditedInPlaceAsRichMessage(t *testing.T) {
	raw, srv := newRawServer(t)
	tb := newTestBot()
	tb.noRich = false
	tb.api.card = cardFix(7, nil)
	e := entryFix(7, apiclient.Planned, 0, p(int32(24)))
	tb.api.addRes = &apiclient.CreateResult{Entry: *e, Created: true}
	tg, err := bot.New("123:TEST", tb.options(bot.WithServerURL(srv.URL), bot.WithNotAsyncHandlers())...)
	if err != nil {
		t.Fatal(err)
	}
	tb.Bot.tg = tg

	press := func(data string, msgID int, richMsg bool) {
		u := cbUpdate(data, msgID, false)
		if richMsg {
			u.CallbackQuery.Message.Message.RichMessage = &models.RichMessage{}
		}
		tg.ProcessUpdate(context.Background(), u)
	}
	press("t:7:s.1", 50, false)  // обычное сообщение правится в rich-карточку
	press("a:7:p:s.1", 50, true) // и дальше правится как rich

	raw.mu.Lock()
	defer raw.mu.Unlock()
	if len(raw.calls) < 2 || raw.calls[0] != "editMessageText" {
		t.Fatalf("карточка — правка, а не новое сообщение: %v", raw.calls)
	}
	for _, c := range raw.calls {
		if c == "sendRichMessage" || c == "sendMessage" {
			t.Fatalf("новое сообщение там, где нужна правка: %v", raw.calls)
		}
	}
	first := raw.bodies[0]
	rm, _ := first["rich_message"].(map[string]any)
	html, _ := rm["html"].(string)
	if !strings.Contains(html, "<table bordered>") || !strings.HasPrefix(html, "<img src=") {
		t.Errorf("editMessageText первой карточки: %v", first)
	}
	if first["reply_markup"] == nil || first["chat_id"] == nil {
		t.Errorf("клавиатура и чат в запросе: %v", first)
	}
	var edit map[string]any
	for i, c := range raw.calls {
		if c == "editMessageText" && i > 0 {
			edit = raw.bodies[i]
			break
		}
	}
	erm, _ := edit["rich_message"].(map[string]any)
	if erm == nil || !strings.Contains(erm["html"].(string), "Статус: Запланировано") {
		t.Errorf("editMessageText с rich_message: %v", edit)
	}
	t.Logf("editMessageText body: text=%q has_rich=%v", edit["text"], erm != nil)
}
