package main

import (
	"context"
	"encoding/json"
	"fmt"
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
	"github.com/ametas/anime-digest/libs/go/botmw"
)

const testToken = "123:test"

// fakeTelegram отдаёт заготовленные апдейты (один раз) и записывает отправленные сообщения.
type fakeTelegram struct {
	mu      sync.Mutex
	updates []string
	served  bool
	sent    []sentMessage
}

type sentMessage struct {
	Text   string
	Markup string
}

func (f *fakeTelegram) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	_ = r.ParseMultipartForm(1 << 20)
	w.Header().Set("Content-Type", "application/json")
	switch {
	case strings.HasSuffix(r.URL.Path, "/getUpdates"):
		f.mu.Lock()
		first := !f.served
		f.served = true
		f.mu.Unlock()
		if first {
			_, _ = io.WriteString(w, `{"ok":true,"result":[`+strings.Join(f.updates, ",")+`]}`)
			return
		}
		time.Sleep(50 * time.Millisecond)
		_, _ = io.WriteString(w, `{"ok":true,"result":[]}`)
	case strings.HasSuffix(r.URL.Path, "/sendMessage"):
		f.mu.Lock()
		f.sent = append(f.sent, sentMessage{Text: r.FormValue("text"), Markup: r.FormValue("reply_markup")})
		f.mu.Unlock()
		_ = json.NewEncoder(w).Encode(map[string]any{"ok": true, "result": map[string]any{
			"message_id": 2, "date": 1, "chat": map[string]any{"id": 42, "type": "private"}}})
	default:
		_, _ = io.WriteString(w, `{"ok":true,"result":true}`)
	}
}

func (f *fakeTelegram) messages() []sentMessage {
	f.mu.Lock()
	defer f.mu.Unlock()
	return append([]sentMessage(nil), f.sent...)
}

func messageUpdate(id int, text string) string {
	entities := ""
	if strings.HasPrefix(text, "/") {
		cmd := strings.Fields(text)[0]
		entities = fmt.Sprintf(`,"entities":[{"type":"bot_command","offset":0,"length":%d}]`, len(cmd))
	}
	return fmt.Sprintf(`{"update_id":%d,"message":{"message_id":%d,"from":{"id":42,"is_bot":false,"first_name":"T","username":"anna","language_code":"ru"},`+
		`"chat":{"id":42,"type":"private"},"date":1,"text":%q%s}}`, id, id, text, entities)
}

type apiCall struct {
	Path, Token, User, Referral, RequestID, Body string
}

type fakeAPI struct {
	mu    sync.Mutex
	calls []apiCall
	// routes: путь → (статус, тело, content-type); нет маршрута — 404
	routes map[string]route
}

type route struct {
	status int
	body   string
	typ    string
}

func ok(body string) route { return route{200, body, "application/json"} }
func problem(status int, body string) route {
	return route{status, body, "application/problem+json"}
}

func (a *fakeAPI) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	body, _ := io.ReadAll(r.Body)
	a.mu.Lock()
	a.calls = append(a.calls, apiCall{
		Path: r.URL.Path, Token: r.Header.Get("X-Service-Token"), User: r.Header.Get("X-On-Behalf-Of"),
		Referral: r.Header.Get("X-Referral-Code"), RequestID: r.Header.Get("X-Request-Id"), Body: string(body),
	})
	a.mu.Unlock()
	rt, found := a.routes[r.URL.Path]
	if !found {
		http.NotFound(w, r)
		return
	}
	w.Header().Set("Content-Type", rt.typ)
	w.WriteHeader(rt.status)
	_, _ = io.WriteString(w, rt.body)
}

func (a *fakeAPI) called(path string) []apiCall {
	a.mu.Lock()
	defer a.mu.Unlock()
	var out []apiCall
	for _, c := range a.calls {
		if c.Path == path {
			out = append(out, c)
		}
	}
	return out
}

// runBot поднимает настоящий bot.Bot с middleware против фейковых Telegram и API и ждёт `want` ответов.
func runBot(t *testing.T, api *fakeAPI, want int, updates ...string) []sentMessage {
	t.Helper()
	apiSrv := httptest.NewServer(api)
	defer apiSrv.Close()
	tgFake := &fakeTelegram{updates: updates}
	tgSrv := httptest.NewServer(tgFake)
	defer tgSrv.Close()

	hub, err := apiclient.NewHub(apiSrv.URL, "svc-token")
	if err != nil {
		t.Fatal(err)
	}
	log := slog.New(slog.NewTextHandler(io.Discard, nil))
	b := &Bot{api: hub, mw: botmw.New(botmw.Config{API: hub, BotCode: "template", Log: log}), log: log}
	tg, err := bot.New(testToken, b.options(bot.WithServerURL(tgSrv.URL))...)
	if err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	go tg.Start(ctx)

	deadline := time.Now().Add(5 * time.Second)
	for time.Now().Before(deadline) {
		if msgs := tgFake.messages(); len(msgs) >= want {
			return msgs
		}
		time.Sleep(20 * time.Millisecond)
	}
	t.Fatalf("бот ответил %d раз(а) из %d: %+v", len(tgFake.messages()), want, tgFake.messages())
	return nil
}

func baseRoutes() map[string]route {
	return map[string]route{
		"/v1/me/bot-state": ok(`{"bot_code":"template","status":"active","last_seen_at":null}`),
		"/v1/ping":         ok(`{"pong":true,"service":"template","scopes":["bot"]}`),
	}
}

func TestStartRepliesPongThroughTheMiddlewareAndCallsAPI(t *testing.T) {
	api := &fakeAPI{routes: baseRoutes()}
	msgs := runBot(t, api, 1, messageUpdate(1, "/start ref_0123456789-from_diary"))
	if msgs[0].Text != "pong" {
		t.Fatalf("reply = %q, want pong", msgs[0].Text)
	}

	state := api.called("/v1/me/bot-state")
	if len(state) != 1 {
		t.Fatalf("middleware должен один раз сообщить состояние: %+v", api.calls)
	}
	if state[0].Token != "svc-token" || state[0].User != "42" || state[0].Referral != "0123456789" {
		t.Errorf("заголовки bot-state: %+v", state[0])
	}
	if !strings.Contains(state[0].Body, `"event":"start"`) || !strings.Contains(state[0].Body, `"username":"anna"`) {
		t.Errorf("тело bot-state: %s", state[0].Body)
	}
	ping := api.called("/v1/ping")
	if len(ping) != 1 || ping[0].RequestID == "" || ping[0].RequestID != state[0].RequestID {
		t.Errorf("X-Request-Id должен быть общим на апдейт: ping=%+v state=%+v", ping, state)
	}
}

func TestStartDoesNotSayPongWhenTheAPIFails(t *testing.T) {
	api := &fakeAPI{routes: map[string]route{
		"/v1/me/bot-state": problem(500, `{"code":"internal","detail":"boom","status":500}`),
		"/v1/ping":         problem(500, `{"code":"internal","detail":"boom","status":500}`),
	}}
	msgs := runBot(t, api, 1, messageUpdate(1, "/start"))
	if msgs[0].Text == "pong" || !strings.Contains(msgs[0].Text, "API недоступен") {
		t.Fatalf("reply = %q", msgs[0].Text)
	}
}

func TestPlanShowsTheTariffAndLimits(t *testing.T) {
	routes := baseRoutes()
	routes["/v1/me/entitlements"] = ok(`{"plan":{"code":"free","name":"Free","ends_at":null,"auto_renew":null,"source":null,"subscription_id":null},
	  "features":[
	    {"key":"diary.max_entries","kind":"limit","enabled":true,"limit":300,"period":"none","used":12,"remaining":288,"period_start":"1970-01-01","description":null},
	    {"key":"diary.import","kind":"flag","enabled":false,"limit":null,"period":"none","used":null,"remaining":null,"period_start":null,"description":null}]}`)
	msgs := runBot(t, &fakeAPI{routes: routes}, 1, messageUpdate(1, "/plan"))
	for _, want := range []string{"Free", "diary.max_entries: 12 из 300", "diary.import: недоступно на вашем тарифе"} {
		if !strings.Contains(msgs[0].Text, want) {
			t.Errorf("в ответе нет %q:\n%s", want, msgs[0].Text)
		}
	}
}

func TestUseConsumesALimit(t *testing.T) {
	routes := baseRoutes()
	routes["/v1/me/usage/diary.max_entries"] = ok(`{"key":"diary.max_entries","used":3,"limit":10,"remaining":7,"period":"none","period_start":"1970-01-01"}`)
	api := &fakeAPI{routes: routes}
	msgs := runBot(t, api, 1, messageUpdate(1, "/use diary.max_entries"))
	if !strings.Contains(msgs[0].Text, "Использовано: 3 из 10") {
		t.Errorf("reply = %q", msgs[0].Text)
	}
	if len(api.called("/v1/me/usage/diary.max_entries")) != 1 {
		t.Errorf("лимит должен потребляться один раз: %+v", api.calls)
	}
}

func TestExhaustedLimitShowsAButtonToTheHub(t *testing.T) {
	routes := baseRoutes()
	routes["/v1/me/usage/diary.max_entries"] = problem(429,
		`{"type":"x","title":"Limit exceeded","status":429,"code":"limit_exceeded","detail":"limit exhausted","request_id":"r","extra":{"feature":"diary.max_entries","limit":10,"used":10}}`)
	routes["/v1/bots"] = ok(`[{"code":"hub","name":"Хаб","description":null,"username":"anime_hub_bot","url":"https://t.me/anime_hub_bot"}]`)
	msgs := runBot(t, &fakeAPI{routes: routes}, 1, messageUpdate(1, "/use diary.max_entries"))

	if !strings.Contains(msgs[0].Text, "Лимит исчерпан") || !strings.Contains(msgs[0].Text, "10 из 10") {
		t.Errorf("текст: %q", msgs[0].Text)
	}
	if !strings.Contains(msgs[0].Markup, "https://t.me/anime_hub_bot?start=from_template-plan_pro") || !strings.Contains(msgs[0].Markup, "Купить Pro") {
		t.Errorf("кнопка в хаб с контекстом не найдена: %s", msgs[0].Markup)
	}
}

func TestUseWithoutAKeyExplainsUsage(t *testing.T) {
	msgs := runBot(t, &fakeAPI{routes: baseRoutes()}, 1, messageUpdate(1, "/use"))
	if !strings.Contains(msgs[0].Text, "/use diary.max_entries") {
		t.Errorf("reply = %q", msgs[0].Text)
	}
}
