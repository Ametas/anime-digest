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
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

const modChat = int64(-1001234567890)

type tgCall struct {
	Method string
	Form   map[string]string
}

// reviewTG — фальшивый Telegram для проверки сайтов: пишет вызовы, ответы на sendMessage можно подменить сценарием.
type reviewTG struct {
	mu        sync.Mutex
	calls     []tgCall
	nextTopic int
	sendErrs  []string // описания ошибок для следующих sendMessage (по одной на вызов)
	member    string   // статус участника в getChatMember
}

func (f *reviewTG) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	_ = r.ParseMultipartForm(1 << 20)
	method := r.URL.Path[strings.LastIndex(r.URL.Path, "/")+1:]
	form := map[string]string{}
	for k := range r.Form {
		form[k] = r.FormValue(k)
	}
	if r.MultipartForm != nil {
		for k, v := range r.MultipartForm.Value {
			form[k] = v[0]
		}
	}
	f.mu.Lock()
	f.calls = append(f.calls, tgCall{method, form})
	f.mu.Unlock()
	w.Header().Set("Content-Type", "application/json")
	fail := func(desc string) {
		w.WriteHeader(400)
		_ = json.NewEncoder(w).Encode(map[string]any{"ok": false, "error_code": 400, "description": desc})
	}
	okResult := func(v any) { _ = json.NewEncoder(w).Encode(map[string]any{"ok": true, "result": v}) }
	switch method {
	case "createForumTopic":
		f.mu.Lock()
		f.nextTopic++
		id := 100 + f.nextTopic
		f.mu.Unlock()
		okResult(map[string]any{"message_thread_id": id, "name": form["name"], "icon_color": 1})
	case "sendMessage":
		f.mu.Lock()
		var desc string
		if len(f.sendErrs) > 0 {
			desc, f.sendErrs = f.sendErrs[0], f.sendErrs[1:]
		}
		f.mu.Unlock()
		if desc != "" {
			fail(desc)
			return
		}
		okResult(map[string]any{"message_id": 9, "date": 1, "chat": map[string]any{"id": modChat, "type": "supergroup"}})
	case "getChatMember":
		st := f.member
		okResult(map[string]any{"status": st, "user": map[string]any{"id": 5, "is_bot": false, "first_name": "A"}})
	case "editMessageText":
		okResult(map[string]any{"message_id": 9, "date": 1, "chat": map[string]any{"id": modChat, "type": "supergroup"}})
	default:
		okResult(true)
	}
}

func (f *reviewTG) of(method string) []tgCall {
	f.mu.Lock()
	defer f.mu.Unlock()
	var out []tgCall
	for _, c := range f.calls {
		if c.Method == method {
			out = append(out, c)
		}
	}
	return out
}

type verdictAPI struct {
	HubAPI
	mu    sync.Mutex
	calls []string
	res   apiclient.SiteReview
	err   error
}

func (a *verdictAPI) SiteVerdict(_ context.Context, siteID, mod int64, approve bool) (*apiclient.SiteReview, error) {
	a.mu.Lock()
	defer a.mu.Unlock()
	a.calls = append(a.calls, strings.Join([]string{itoa(siteID), itoa(mod), map[bool]string{true: "approve", false: "reject"}[approve]}, ":"))
	if a.err != nil {
		return nil, a.err
	}
	res := a.res
	return &res, nil
}

func itoa(v int64) string { b, _ := json.Marshal(v); return string(b) }

type harness struct {
	b   *Bot
	tg  *reviewTG
	api *verdictAPI
}

func newHarness(t *testing.T, chat int64) *harness {
	t.Helper()
	f := &reviewTG{member: "administrator"}
	srv := httptest.NewServer(f)
	t.Cleanup(srv.Close)
	tg, err := bot.New("123:test", bot.WithServerURL(srv.URL), bot.WithSkipGetMe())
	if err != nil {
		t.Fatal(err)
	}
	api := &verdictAPI{res: apiclient.SiteReview{Id: 7, Host: "site.example", SampleUrl: "https://site.example/a", Status: "approved", Changed: true}}
	b := &Bot{
		api: api, log: slog.New(slog.NewTextHandler(io.Discard, nil)),
		chatID: chat, topicName: "Проверка сайтов", kv: &memKV{}, tg: tg,
		now: func() time.Time { return time.Date(2026, 12, 3, 10, 5, 0, 0, time.UTC) },
	}
	return &harness{b: b, tg: f, api: api}
}

func reviewEvent(id string, siteID int64) redisconsumer.Event {
	data := `{"site_id":` + itoa(siteID) + `,"host":"site.example","sample_url":"https://site.example/a"}`
	return redisconsumer.Event{ID: "1-0", Fields: map[string]string{"event_id": id, "topic": topicSiteReview, "v": "1", "data": data}}
}

func pressUpdate(chat, user int64, data string) *models.Update {
	return &models.Update{CallbackQuery: &models.CallbackQuery{
		ID: "cb1", Data: data, From: models.User{ID: user, FirstName: "Анна", Username: "anna"},
		Message: models.MaybeInaccessibleMessage{Type: models.MaybeInaccessibleMessageTypeMessage, Message: &models.Message{ID: 9, Chat: models.Chat{ID: chat, Type: "supergroup"}}},
	}}
}

func TestTheBotCreatesItsOwnTopicOnceAndPostsReviewsIntoIt(t *testing.T) {
	h := newHarness(t, modChat)
	for _, id := range []string{"e1", "e2"} {
		if err := h.b.handleDomainEvent(context.Background(), reviewEvent(id, 7)); err != nil {
			t.Fatal(err)
		}
	}
	if n := len(h.tg.of("createForumTopic")); n != 1 {
		t.Fatalf("топик создан %d раз, нужен один", n)
	}
	sent := h.tg.of("sendMessage")
	if len(sent) != 2 || sent[0].Form["message_thread_id"] != "101" {
		t.Fatalf("сообщения должны идти в созданный топик: %+v", sent)
	}
	if !strings.Contains(sent[0].Form["text"], "site.example") || !strings.Contains(sent[0].Form["text"], "https://site.example/a") {
		t.Errorf("в сообщении нет сайта: %q", sent[0].Form["text"])
	}
	for _, want := range []string{"sv:7:a", "sv:7:r", "success", "danger"} {
		if !strings.Contains(sent[0].Form["reply_markup"], want) {
			t.Errorf("в клавиатуре нет %q: %s", want, sent[0].Form["reply_markup"])
		}
	}
	if strings.Contains(sent[0].Form["text"], "user") {
		t.Errorf("в сообщении не должно быть данных пользователя")
	}
}

func TestADeletedTopicIsRecreatedAndAClosedOneIsReopened(t *testing.T) {
	h := newHarness(t, modChat)
	if err := h.b.handleDomainEvent(context.Background(), reviewEvent("e1", 7)); err != nil {
		t.Fatal(err)
	}
	h.tg.mu.Lock()
	h.tg.sendErrs = []string{"Bad Request: message thread not found"}
	h.tg.mu.Unlock()
	if err := h.b.handleDomainEvent(context.Background(), reviewEvent("e2", 8)); err != nil {
		t.Fatal(err)
	}
	if n := len(h.tg.of("createForumTopic")); n != 2 {
		t.Fatalf("топик должен быть создан заново: %d созданий", n)
	}
	last := h.tg.of("sendMessage")
	if got := last[len(last)-1].Form["message_thread_id"]; got != "102" {
		t.Errorf("повторная отправка должна идти в новый топик, получили %q", got)
	}

	h.tg.mu.Lock()
	h.tg.sendErrs = []string{"Bad Request: TOPIC_CLOSED"}
	h.tg.mu.Unlock()
	if err := h.b.handleDomainEvent(context.Background(), reviewEvent("e3", 9)); err != nil {
		t.Fatal(err)
	}
	if n := len(h.tg.of("reopenForumTopic")); n != 1 {
		t.Fatalf("закрытый топик нужно открыть: %d вызовов", n)
	}
	if n := len(h.tg.of("createForumTopic")); n != 2 {
		t.Errorf("закрытый топик не пересоздаём: %d созданий", n)
	}
}

func TestWithoutAChatTheEventStaysPendingAndNothingIsSent(t *testing.T) {
	h := newHarness(t, 0)
	if err := h.b.handleDomainEvent(context.Background(), reviewEvent("e1", 7)); err == nil {
		t.Fatal("без чата событие должно вернуть ошибку, чтобы остаться в pending")
	}
	if len(h.tg.calls) != 0 {
		t.Errorf("в Telegram ничего не должно уходить: %+v", h.tg.calls)
	}
	// чужие и испорченные события не мешают
	bad := redisconsumer.Event{Fields: map[string]string{"event_id": "x", "topic": topicSiteReview, "data": `{"site_id":0}`}}
	other := redisconsumer.Event{Fields: map[string]string{"event_id": "y", "topic": "diary.entry_added", "data": `{}`}}
	for _, ev := range []redisconsumer.Event{bad, other} {
		if err := h.b.handleDomainEvent(context.Background(), ev); err != nil {
			t.Errorf("событие %v должно быть отброшено без ошибки: %v", ev.Fields["topic"], err)
		}
	}
}

func TestOnlyChatAdminsCanDecideAndTheMessageBecomesTheVerdict(t *testing.T) {
	h := newHarness(t, modChat)
	h.tg.member = "member"
	h.b.handleVerdict(context.Background(), h.b.tg, pressUpdate(modChat, 5, "sv:7:a"))
	if len(h.api.calls) != 0 || len(h.tg.of("editMessageText")) != 0 {
		t.Fatalf("обычный участник ничего не меняет: api=%v edits=%d", h.api.calls, len(h.tg.of("editMessageText")))
	}
	ans := h.tg.of("answerCallbackQuery")
	if len(ans) != 1 || ans[0].Form["show_alert"] != "true" || !strings.Contains(ans[0].Form["text"], "админы") {
		t.Errorf("неадмину нужно сообщить, что решают админы: %+v", ans)
	}

	for _, st := range []string{"administrator", "creator"} {
		h2 := newHarness(t, modChat)
		h2.tg.member = st
		h2.b.handleVerdict(context.Background(), h2.b.tg, pressUpdate(modChat, 5, "sv:7:a"))
		if len(h2.api.calls) != 1 || h2.api.calls[0] != "7:5:approve" {
			t.Fatalf("%s: вердикт не передан в API: %v", st, h2.api.calls)
		}
		edits := h2.tg.of("editMessageText")
		if len(edits) != 1 {
			t.Fatalf("%s: сообщение должно быть переписано", st)
		}
		text := edits[0].Form["text"]
		for _, want := range []string{"✅ Сайт одобрен", "site.example", "Анна (@anna)", "03.12.2026 10:05 UTC"} {
			if !strings.Contains(text, want) {
				t.Errorf("%s: в итоге нет %q: %q", st, want, text)
			}
		}
		if strings.Contains(edits[0].Form["reply_markup"], "callback_data") {
			t.Errorf("%s: кнопки должны исчезнуть: %s", st, edits[0].Form["reply_markup"])
		}
	}
}

func TestRejectAndALateSecondVerdictShowTheEffectiveDecision(t *testing.T) {
	h := newHarness(t, modChat)
	h.api.res = apiclient.SiteReview{Id: 7, Host: "site.example", SampleUrl: "https://site.example/a", Status: "rejected", Changed: true}
	h.b.handleVerdict(context.Background(), h.b.tg, pressUpdate(modChat, 5, "sv:7:r"))
	if h.api.calls[0] != "7:5:reject" {
		t.Fatalf("calls = %v", h.api.calls)
	}
	if text := h.tg.of("editMessageText")[0].Form["text"]; !strings.Contains(text, "🚫 Сайт отклонён") {
		t.Errorf("итог отклонения: %q", text)
	}

	h2 := newHarness(t, modChat)
	h2.api.res = apiclient.SiteReview{Id: 7, Host: "site.example", SampleUrl: "https://site.example/a", Status: "approved", Changed: false}
	h2.b.handleVerdict(context.Background(), h2.b.tg, pressUpdate(modChat, 5, "sv:7:r"))
	text := h2.tg.of("editMessageText")[0].Form["text"]
	if !strings.Contains(text, "уже решено: одобрен") || strings.Contains(text, "Решил") {
		t.Errorf("поздний вердикт должен показать действующее решение: %q", text)
	}
}

func TestPressesOutsideTheModerationChatOrWithBadDataDoNothing(t *testing.T) {
	h := newHarness(t, modChat)
	h.b.handleVerdict(context.Background(), h.b.tg, pressUpdate(-100999, 5, "sv:7:a"))
	h.b.handleVerdict(context.Background(), h.b.tg, pressUpdate(modChat, 5, "sv:x:a"))
	h.b.handleVerdict(context.Background(), h.b.tg, pressUpdate(modChat, 5, "sv:7:z"))
	if len(h.api.calls) != 0 || len(h.tg.of("getChatMember")) != 0 || len(h.tg.of("editMessageText")) != 0 {
		t.Fatalf("ничего не должно происходить: api=%v tg=%+v", h.api.calls, h.tg.calls)
	}
}

func TestAnAPIFailureKeepsTheButtons(t *testing.T) {
	h := newHarness(t, modChat)
	h.api.err = &apiclient.APIError{Status: 500, Code: "internal"}
	h.b.handleVerdict(context.Background(), h.b.tg, pressUpdate(modChat, 5, "sv:7:a"))
	if len(h.tg.of("editMessageText")) != 0 {
		t.Fatal("при сбое API сообщение не меняем: кнопки нужны для повторного нажатия")
	}
	if ans := h.tg.of("answerCallbackQuery"); len(ans) != 1 || ans[0].Form["show_alert"] != "true" {
		t.Errorf("модератору нужно сказать о сбое: %+v", ans)
	}
}

func TestParseChatID(t *testing.T) {
	for raw, want := range map[string]int64{"": 0, " -1001234567890 ": -1001234567890} {
		if got, err := parseChatID(raw); err != nil || got != want {
			t.Errorf("parseChatID(%q) = %d, %v", raw, got, err)
		}
	}
	for _, raw := range []string{"abc", "0", "-100x"} {
		if _, err := parseChatID(raw); err == nil {
			t.Errorf("parseChatID(%q) должен вернуть ошибку", raw)
		}
	}
}
