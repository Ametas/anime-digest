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
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// tgServer — фейковый Bot API по HTTP: запоминает методы и тела запросов, на всё отвечает ok.
type tgServer struct {
	mu    sync.Mutex
	calls []tgCall
	srv   *httptest.Server
}

type tgCall struct {
	Method string
	Body   map[string]any
}

func newTGServer(t *testing.T) *tgServer {
	s := &tgServer{}
	s.srv = httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		body := map[string]any{}
		if strings.HasPrefix(r.Header.Get("Content-Type"), "multipart/") {
			// go-telegram/bot шлёт параметры как form-data; значения приходят строками
			if r.ParseMultipartForm(1<<20) == nil {
				for k, v := range r.MultipartForm.Value {
					body[k] = v[0]
				}
			}
		} else {
			raw, _ := io.ReadAll(r.Body)
			_ = json.Unmarshal(raw, &body)
		}
		method := r.URL.Path[strings.LastIndex(r.URL.Path, "/")+1:]
		s.mu.Lock()
		s.calls = append(s.calls, tgCall{method, body})
		s.mu.Unlock()
		result := any(true)
		if method == "sendMessage" || method == "editMessageText" {
			result = map[string]any{"message_id": 1, "date": 0, "chat": map[string]any{"id": 1, "type": "private"}}
		}
		_ = json.NewEncoder(w).Encode(map[string]any{"ok": true, "result": result})
	}))
	t.Cleanup(s.srv.Close)
	return s
}

func (s *tgServer) find(method string) []tgCall {
	s.mu.Lock()
	defer s.mu.Unlock()
	var out []tgCall
	for _, c := range s.calls {
		if c.Method == method {
			out = append(out, c)
		}
	}
	return out
}

// wired собирает настоящий bot.Bot с теми же опциями и middleware, что в проде.
func wired(t *testing.T) (*bot.Bot, *Hub, *fakeAPI, *tgServer, *memPending) {
	t.Helper()
	tgs := newTGServer(t)
	api := &fakeAPI{
		profile: apiclient.Profile{UserId: 1, Language: "ru", Timezone: "Europe/Moscow", Dubs: apiclient.DubsAuto, Settings: apiclient.Settings{DigestTime: "09:00", NotificationsEnabled: true}},
		ent:     apiclient.Entitlements{Plan: apiclient.PlanState{Code: "free", Name: "Free"}},
	}
	pend := &memPending{}
	log := slog.New(slog.NewTextHandler(io.Discard, nil))
	h := &Hub{
		api: api, state: &memState{}, pending: pend, live: spa.NewMemStore(), log: log,
		mw:  botmw.New(botmw.Config{API: api, BotCode: "hub", Log: log}),
		cfg: Config{Common: botrun.Common{Name: "hub"}},
	}
	b, err := bot.New("123:TEST", h.options(bot.WithServerURL(tgs.srv.URL), bot.WithNotAsyncHandlers())...)
	if err != nil {
		t.Fatal(err)
	}
	h.tg = b
	return b, h, api, tgs, pend
}

func TestWiredPreCheckoutQueryReachesThePaymentCheckAndIsAnswered(t *testing.T) {
	b, _, api, tgs, _ := wired(t)
	api.preDec = &apiclient.PreCheckoutDecision{Ok: true}

	b.ProcessUpdate(context.Background(), &models.Update{ID: 1, PreCheckoutQuery: &models.PreCheckoutQuery{
		ID: "pcq-7", From: &models.User{ID: testUser}, Currency: "XTR", TotalAmount: 299, InvoicePayload: "payload-1",
	}})

	if api.called("PreCheckout") != 1 || api.preReqs[0].Payload != "payload-1" {
		t.Fatalf("проверка платежа в API: %v %+v", api.calls, api.preReqs)
	}
	ans := tgs.find("answerPreCheckoutQuery")
	if len(ans) != 1 || ans[0].Body["pre_checkout_query_id"] != "pcq-7" || ans[0].Body["ok"] != "true" {
		t.Fatalf("ответ Telegram: %+v", ans)
	}
	if api.users[0] != testUser {
		t.Errorf("вызов от имени плательщика: %v", api.users)
	}
}

func TestWiredSuccessfulPaymentIsRecordedWithTheUsersIdentityAndConfirmed(t *testing.T) {
	b, _, api, tgs, _ := wired(t)
	api.recorded = recordedFixture(false, false)

	b.ProcessUpdate(context.Background(), &models.Update{ID: 2, Message: &models.Message{
		ID: 5, From: &models.User{ID: testUser, LanguageCode: "ru"}, Chat: models.Chat{ID: testUser, Type: models.ChatTypePrivate},
		SuccessfulPayment: &models.SuccessfulPayment{Currency: "XTR", TotalAmount: 299, InvoicePayload: "payload-1", TelegramPaymentChargeID: "ch-1"},
	}})

	if api.called("RecordPayment") != 1 || api.recordedReq[0].TelegramPaymentChargeId != "ch-1" {
		t.Fatalf("запись платежа: %v %+v", api.calls, api.recordedReq)
	}
	// middleware создал/обновил пользователя ДО записи платежа (первый вызов с X-On-Behalf-Of)
	if api.calls[0] != "BotState" {
		t.Errorf("первым должен идти bot-state: %v", api.calls)
	}
	sent := tgs.find("sendMessage")
	if len(sent) != 1 || !strings.Contains(sent[0].Body["text"].(string), "Pro активирован") {
		t.Errorf("подтверждение: %+v", sent)
	}
}

func TestWiredMyChatMemberBlocksTheBotAndShowsNothing(t *testing.T) {
	b, _, api, tgs, _ := wired(t)
	b.ProcessUpdate(context.Background(), &models.Update{ID: 3, MyChatMember: &models.ChatMemberUpdated{
		Chat: models.Chat{ID: testUser, Type: models.ChatTypePrivate}, From: models.User{ID: testUser},
		OldChatMember: models.ChatMember{Type: models.ChatMemberTypeMember, Member: &models.ChatMemberMember{User: &models.User{ID: 1}}},
		NewChatMember: models.ChatMember{Type: models.ChatMemberTypeBanned, Banned: &models.ChatMemberBanned{User: &models.User{ID: 1}}},
	}})
	if api.called("BotState") != 1 {
		t.Fatalf("статус бота должен уйти в API: %v", api.calls)
	}
	if len(tgs.calls) != 0 {
		t.Errorf("на блокировку бот ничего не отвечает: %+v", tgs.calls)
	}
}

func TestWiredStartCommandShowsTheMenuThroughTheRealClient(t *testing.T) {
	b, _, api, tgs, _ := wired(t)
	b.ProcessUpdate(context.Background(), &models.Update{ID: 4, Message: &models.Message{
		ID: 1, Text: "/start", From: &models.User{ID: testUser, LanguageCode: "ru"},
		Chat:     models.Chat{ID: testUser, Type: models.ChatTypePrivate},
		Entities: []models.MessageEntity{{Type: models.MessageEntityTypeBotCommand, Offset: 0, Length: 6}},
	}})
	if api.called("BotState") != 1 {
		t.Errorf("middleware: %v", api.calls)
	}
	sent := tgs.find("sendMessage")
	if len(sent) != 1 || sent[0].Body["reply_markup"] == nil {
		t.Fatalf("меню с кнопками: %+v", sent)
	}
}

func TestWiredSlowAPIDoesNotBlockPreCheckoutPastTheBudget(t *testing.T) {
	prev := preCheckoutAPIBudget
	preCheckoutAPIBudget = 80 * time.Millisecond
	defer func() { preCheckoutAPIBudget = prev }()

	b, _, api, tgs, _ := wired(t)
	api.preBlock = true
	done := make(chan struct{})
	go func() {
		b.ProcessUpdate(context.Background(), &models.Update{ID: 5, PreCheckoutQuery: &models.PreCheckoutQuery{
			ID: "pcq-slow", From: &models.User{ID: testUser}, Currency: "XTR", TotalAmount: 1, InvoicePayload: "p",
		}})
		close(done)
	}()
	select {
	case <-done:
	case <-time.After(3 * time.Second):
		t.Fatal("pre_checkout_query не отвечен вовремя")
	}
	ans := tgs.find("answerPreCheckoutQuery")
	if len(ans) != 1 || ans[0].Body["ok"] == "true" {
		t.Errorf("при зависшем API платёж отклоняется: %+v", ans)
	}
}
