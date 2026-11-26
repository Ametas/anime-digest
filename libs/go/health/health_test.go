package health

import (
	"net/http"
	"net/http/httptest"
	"testing"
)

func TestReadiness(t *testing.T) {
	s := New(":0")
	get := func() int {
		rec := httptest.NewRecorder()
		s.Handler().ServeHTTP(rec, httptest.NewRequest(http.MethodGet, "/healthz", nil))
		return rec.Code
	}
	if got := get(); got != http.StatusServiceUnavailable {
		t.Fatalf("before ready: %d", got)
	}
	s.SetReady(true)
	if got := get(); got != http.StatusOK {
		t.Fatalf("after ready: %d", got)
	}
}
