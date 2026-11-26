// Package health — HTTP-эндпоинт готовности бота и проверка для HEALTHCHECK в Docker.
//
// В образах нет curl, поэтому бинарник сам умеет проверять себя: `bot -healthcheck`.
package health

import (
	"context"
	"errors"
	"fmt"
	"net/http"
	"sync/atomic"
	"time"
)

// Server отвечает 200 на /healthz, когда выставлен флаг готовности.
type Server struct {
	ready atomic.Bool
	srv   *http.Server
}

// New создаёт сервер на addr (например ":8080").
func New(addr string) *Server {
	s := &Server{}
	mux := http.NewServeMux()
	mux.HandleFunc("/healthz", func(w http.ResponseWriter, _ *http.Request) {
		if !s.ready.Load() {
			http.Error(w, "not ready", http.StatusServiceUnavailable)
			return
		}
		_, _ = w.Write([]byte("ok"))
	})
	s.srv = &http.Server{Addr: addr, Handler: mux, ReadHeaderTimeout: 5 * time.Second}
	return s
}

// SetReady переключает готовность.
func (s *Server) SetReady(v bool) { s.ready.Store(v) }

// Handler нужен для тестов.
func (s *Server) Handler() http.Handler { return s.srv.Handler }

// Run блокируется до отмены ctx, затем корректно останавливает сервер.
func (s *Server) Run(ctx context.Context) error {
	errCh := make(chan error, 1)
	go func() { errCh <- s.srv.ListenAndServe() }()
	select {
	case err := <-errCh:
		return err
	case <-ctx.Done():
		shutdownCtx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer cancel()
		if err := s.srv.Shutdown(shutdownCtx); err != nil && !errors.Is(err, http.ErrServerClosed) {
			return err
		}
		return nil
	}
}

// Check делает запрос к собственному /healthz; для флага `-healthcheck`.
func Check(addr string) error {
	if len(addr) > 0 && addr[0] == ':' {
		addr = "127.0.0.1" + addr
	}
	client := http.Client{Timeout: 3 * time.Second}
	resp, err := client.Get("http://" + addr + "/healthz")
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return fmt.Errorf("unhealthy: %s", resp.Status)
	}
	return nil
}
