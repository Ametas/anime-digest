package botrun

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/go-telegram/bot"
)

func setEnv(t *testing.T, kv map[string]string) {
	t.Helper()
	for _, k := range []string{"BOT_NAME", "BOT_TOKEN", "API_URL", "SERVICE_TOKEN", "REDIS_URL", "EVENTS_STREAM", "HEALTH_ADDR", "TELEGRAM_API_URL", "TELEGRAM_TEST_ENV"} {
		t.Setenv(k, "")
	}
	for k, v := range kv {
		t.Setenv(k, v)
	}
}

func TestLoadCommonReportsEveryMissingVariableAtOnce(t *testing.T) {
	setEnv(t, nil)
	_, err := LoadCommon()
	if err == nil {
		t.Fatal("без переменных ждём ошибку")
	}
	for _, k := range []string{"BOT_NAME", "BOT_TOKEN", "API_URL", "SERVICE_TOKEN", "REDIS_URL"} {
		if !strings.Contains(err.Error(), k) {
			t.Errorf("в ошибке нет %s: %v", k, err)
		}
	}
}

func TestLoadCommonDefaultsAndTestEnvFlag(t *testing.T) {
	base := map[string]string{"BOT_NAME": "x", "BOT_TOKEN": "1:t", "API_URL": "http://api", "SERVICE_TOKEN": "s", "REDIS_URL": "redis://r"}
	setEnv(t, base)
	c, err := LoadCommon()
	if err != nil || c.EventsStream != "events" || c.HealthAddr != ":8080" || c.TestEnv {
		t.Fatalf("умолчания: %+v %v", c, err)
	}
	setEnv(t, base)
	t.Setenv("TELEGRAM_TEST_ENV", "true")
	if c, err = LoadCommon(); err != nil || !c.TestEnv {
		t.Errorf("TELEGRAM_TEST_ENV=true: %+v %v", c, err)
	}
	t.Setenv("TELEGRAM_TEST_ENV", "maybe")
	if _, err = LoadCommon(); err == nil {
		t.Errorf("непонятное значение — ошибка")
	}
}

// fakeTG отвечает на getMe; getUpdates держит открытым, как long polling.
func fakeTG(t *testing.T, username string) *bot.Bot {
	t.Helper()
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		switch {
		case strings.HasSuffix(r.URL.Path, "/getMe"):
			_ = json.NewEncoder(w).Encode(map[string]any{"ok": true, "result": map[string]any{"id": 1, "is_bot": true, "first_name": "b", "username": username}})
		default:
			_, _ = io.WriteString(w, `{"ok":true,"result":[]}`)
		}
	}))
	t.Cleanup(srv.Close)
	tg, err := bot.New("1:t", bot.WithSkipGetMe(), bot.WithServerURL(srv.URL))
	if err != nil {
		t.Fatal(err)
	}
	return tg
}

func TestRegisterSelfSendsTheUsernameAndRemembersIt(t *testing.T) {
	tg := fakeTG(t, "anime_bot")
	var sent, remembered string
	registerSelf(context.Background(), slog.New(slog.NewTextHandler(io.Discard, nil)), tg, time.Millisecond,
		func(_ context.Context, u string, _ bool) error { sent = u; return nil },
		func(u string) { remembered = u })
	if sent != "anime_bot" || remembered != "anime_bot" {
		t.Errorf("username: отправлен %q, запомнен %q", sent, remembered)
	}
}

func TestRegisterSelfRetriesAFailingApiAndThenGivesUp(t *testing.T) {
	tg := fakeTG(t, "anime_bot")
	var calls atomic.Int32
	registerSelf(context.Background(), slog.New(slog.NewTextHandler(io.Discard, nil)), tg, time.Millisecond,
		func(context.Context, string, bool) error { calls.Add(1); return errors.New("api down") }, nil)
	if calls.Load() != registerAttempts {
		t.Errorf("попыток %d, ждём %d", calls.Load(), registerAttempts)
	}
	// остановка прерывает ожидание между попытками
	ctx, cancel := context.WithCancel(context.Background())
	cancel()
	calls.Store(0)
	registerSelf(ctx, slog.New(slog.NewTextHandler(io.Discard, nil)), tg, time.Hour,
		func(context.Context, string, bool) error { calls.Add(1); return errors.New("x") }, nil)
	if calls.Load() > 1 {
		t.Errorf("после остановки повторов нет: %d", calls.Load())
	}
}

// Запуск целиком: консьюмер, Telegram, регистрация, готовность. Нужен Redis (TEST_REDIS_URL).
func TestRunStartsEverythingAndStopsOnCancel(t *testing.T) {
	for _, unlisted := range []bool{false, true} {
		t.Run(fmt.Sprintf("unlisted=%v", unlisted), func(t *testing.T) { runUntilCancel(t, unlisted) })
	}
}

// Служебный бот (unlisted) поднимается так же, но в реестр не просится.
func runUntilCancel(t *testing.T, unlisted bool) {
	redisURL := os.Getenv("TEST_REDIS_URL")
	if redisURL == "" {
		t.Skip("TEST_REDIS_URL не задан")
	}
	var mu sync.Mutex
	var registered string
	api := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		if strings.HasSuffix(r.URL.Path, "/v1/bots/self") {
			body, _ := io.ReadAll(r.Body)
			mu.Lock()
			registered = string(body)
			mu.Unlock()
		}
		_, _ = io.WriteString(w, `{"code":"runtest","name":"Run","username":"run_bot"}`)
	}))
	defer api.Close()
	tgSrv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		if strings.HasSuffix(r.URL.Path, "/getMe") {
			_, _ = io.WriteString(w, `{"ok":true,"result":{"id":1,"is_bot":true,"first_name":"b","username":"run_bot"}}`)
			return
		}
		time.Sleep(20 * time.Millisecond)
		_, _ = io.WriteString(w, `{"ok":true,"result":[]}`)
	}))
	defer tgSrv.Close()

	cfg := Common{Name: "runtest", Token: "1:t", APIURL: api.URL, ServiceToken: "s", RedisURL: redisURL,
		EventsStream: "events.runtest", HealthAddr: "127.0.0.1:0", TelegramURL: tgSrv.URL}
	var attached atomic.Bool
	var background atomic.Bool
	ctx, cancel := context.WithCancel(context.Background())
	done := make(chan error, 1)
	go func() {
		done <- Run(ctx, cfg, slog.New(slog.NewTextHandler(io.Discard, nil)), func(rt *Runtime) (*App, error) {
			return &App{
				Unlisted:   unlisted,
				Options:    func(extra ...bot.Option) []bot.Option { return append([]bot.Option{bot.WithSkipGetMe()}, extra...) },
				Attached:   func(*bot.Bot) { attached.Store(true) },
				Background: []func(context.Context, *bot.Bot){func(context.Context, *bot.Bot) { background.Store(true) }},
			}, nil
		})
	}()
	deadline := time.Now().Add(5 * time.Second)
	for time.Now().Before(deadline) {
		mu.Lock()
		got := registered
		mu.Unlock()
		if (got != "" || unlisted) && attached.Load() && background.Load() {
			break
		}
		time.Sleep(20 * time.Millisecond)
	}
	if unlisted {
		time.Sleep(100 * time.Millisecond) // лишняя регистрация успела бы дойти
	}
	mu.Lock()
	got := registered
	mu.Unlock()
	if strings.Contains(got, "run_bot") == unlisted || !attached.Load() || !background.Load() {
		t.Errorf("запуск не дошёл до конца: registered=%q attached=%v background=%v", got, attached.Load(), background.Load())
	}
	cancel()
	select {
	case err := <-done:
		if err != nil && !errors.Is(err, context.Canceled) {
			t.Errorf("остановка: %v", err)
		}
	case <-time.After(5 * time.Second):
		t.Fatal("бот не остановился")
	}
}
