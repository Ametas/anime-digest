// Package logger создаёт slog-логгер с JSON-выводом в stdout.
package logger

import (
	"io"
	"log/slog"
	"os"
	"strings"
)

// New возвращает JSON-логгер с атрибутом service. Уровень берётся из LOG_LEVEL (debug|info|warn|error).
func New(service string) *slog.Logger {
	return NewWriter(os.Stdout, service, os.Getenv("LOG_LEVEL"))
}

// NewWriter — то же, но с явным выводом и уровнем (для тестов).
func NewWriter(w io.Writer, service, level string) *slog.Logger {
	var lvl slog.Level
	switch strings.ToLower(level) {
	case "debug":
		lvl = slog.LevelDebug
	case "warn":
		lvl = slog.LevelWarn
	case "error":
		lvl = slog.LevelError
	default:
		lvl = slog.LevelInfo
	}
	h := slog.NewJSONHandler(w, &slog.HandlerOptions{Level: lvl})
	return slog.New(h).With("service", service)
}
