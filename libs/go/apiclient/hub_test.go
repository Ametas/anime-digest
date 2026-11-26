package apiclient

import (
	"context"
	"io"
	"net/http"
	"net/http/httptest"
	"testing"
)

func newTestHub(t *testing.T, handler http.HandlerFunc) *Hub {
	t.Helper()
	srv := httptest.NewServer(handler)
	t.Cleanup(srv.Close)
	h, err := NewHub(srv.URL, "svc-token")
	if err != nil {
		t.Fatal(err)
	}
	return h
}

func TestHeadersComeFromContext(t *testing.T) {
	var got http.Header
	h := newTestHub(t, func(w http.ResponseWriter, r *http.Request) {
		got = r.Header.Clone()
		w.Header().Set("Content-Type", "application/json")
		_, _ = io.WriteString(w, `{"pong":true,"service":"diary","scopes":["bot"]}`)
	})

	ctx := WithReferralCode(WithRequestID(WithUser(context.Background(), 42), "req-1"), "abcdef0123")
	pong, err := h.Ping(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if !pong.Pong || pong.Service != "diary" {
		t.Fatalf("pong = %+v", pong)
	}
	for header, want := range map[string]string{
		ServiceTokenHeader: "svc-token", OnBehalfOfHeader: "42", RequestIDHeader: "req-1", ReferralCodeHeader: "abcdef0123",
	} {
		if got.Get(header) != want {
			t.Errorf("%s = %q, want %q", header, got.Get(header), want)
		}
	}

	// без контекста пользовательских заголовков нет
	if _, err := h.Ping(context.Background()); err != nil {
		t.Fatal(err)
	}
	if got.Get(OnBehalfOfHeader) != "" || got.Get(ReferralCodeHeader) != "" || got.Get(RequestIDHeader) != "" {
		t.Errorf("лишние заголовки: %v", got)
	}
}

func TestProblemJSONBecomesTypedError(t *testing.T) {
	h := newTestHub(t, func(w http.ResponseWriter, _ *http.Request) {
		w.Header().Set("Content-Type", "application/problem+json")
		w.WriteHeader(http.StatusTooManyRequests)
		_, _ = io.WriteString(w, `{"type":"x","title":"Limit exceeded","status":429,"code":"limit_exceeded","detail":"limit of feature diary.max_entries is exhausted","request_id":"r-9","extra":{"feature":"diary.max_entries","limit":10,"used":10}}`)
	})
	_, err := h.Consume(WithUser(context.Background(), 1), "diary.max_entries", 1)
	ae, ok := AsAPIError(err)
	if !ok {
		t.Fatalf("ожидалась *APIError, получили %v", err)
	}
	if ae.Status != 429 || ae.Code != "limit_exceeded" || ae.RequestID != "r-9" || ae.Extra["feature"] != "diary.max_entries" {
		t.Fatalf("%+v", ae)
	}
	if !IsCode(err, "limit_exceeded") || IsCode(err, "feature_disabled") {
		t.Fatal("IsCode работает неверно")
	}
}

func TestNonProblemErrorsAreStillTyped(t *testing.T) {
	h := newTestHub(t, func(w http.ResponseWriter, _ *http.Request) {
		http.Error(w, "bad gateway", http.StatusBadGateway)
	})
	_, err := h.Me(WithUser(context.Background(), 1))
	ae, ok := AsAPIError(err)
	if !ok || ae.Status != http.StatusBadGateway || ae.Code != "unknown" {
		t.Fatalf("err = %v", err)
	}
}

func TestListsAndPaymentsDecode(t *testing.T) {
	h := newTestHub(t, func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		switch r.URL.Path {
		case "/v1/bots":
			_, _ = io.WriteString(w, `[{"code":"hub","name":"Хаб","username":"anime_hub_bot","url":"https://t.me/anime_hub_bot","description":null}]`)
		case "/v1/payments/successful":
			_, _ = io.WriteString(w, `{"payment_id":7,"duplicate":true,"renewal":false,"anomaly":null,"subscription":{"id":3,"plan_code":"pro","status":"active","source":"payment","starts_at":"2026-01-01T00:00:00Z","ends_at":"2026-01-31T00:00:00Z","auto_renew":true}}`)
		default:
			http.NotFound(w, r)
		}
	})
	bots, err := h.Bots(context.Background())
	if err != nil || len(bots) != 1 || *bots[0].Url != "https://t.me/anime_hub_bot" {
		t.Fatalf("bots = %+v err = %v", bots, err)
	}
	rec, err := h.RecordPayment(WithUser(context.Background(), 1), SuccessfulPaymentRequest{TelegramPaymentChargeId: "c1"})
	if err != nil || !rec.Duplicate || rec.Subscription == nil || !rec.Subscription.AutoRenew {
		t.Fatalf("rec = %+v err = %v", rec, err)
	}
}
