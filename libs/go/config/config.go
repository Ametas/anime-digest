// Package config читает конфигурацию из переменных окружения.
package config

import (
	"fmt"
	"os"
)

// Get возвращает значение переменной или def, если она не задана.
func Get(key, def string) string {
	if v := os.Getenv(key); v != "" {
		return v
	}
	return def
}

// Required возвращает значение переменной или ошибку, если она не задана.
func Required(key string) (string, error) {
	v := os.Getenv(key)
	if v == "" {
		return "", fmt.Errorf("env %s is required", key)
	}
	return v, nil
}

// Loader собирает несколько обязательных переменных и сообщает обо всех пропущенных сразу.
type Loader struct {
	missing []string
}

// Required читает обязательную переменную; пропуск запоминается и возвращается из Err.
func (l *Loader) Required(key string) string {
	v, err := Required(key)
	if err != nil {
		l.missing = append(l.missing, key)
	}
	return v
}

// Err возвращает ошибку со списком всех пропущенных переменных.
func (l *Loader) Err() error {
	if len(l.missing) == 0 {
		return nil
	}
	return fmt.Errorf("missing required env: %v", l.missing)
}
