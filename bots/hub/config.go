package main

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/ametas/anime-digest/libs/go/config"
)

// Config бота-хаба. Токены Telegram и сервисный токен только из env самого бота.
type Config struct {
	Name         string // BOT_NAME ("hub")
	Token        string // BOT_TOKEN — токен Telegram-бота
	APIURL       string // API_URL
	ServiceToken string // SERVICE_TOKEN (scope payments у хаба)
	RedisURL     string // REDIS_URL
	EventsStream string // EVENTS_STREAM
	HealthAddr   string // HEALTH_ADDR
	TelegramURL  string // TELEGRAM_API_URL — для тестов; пусто = api.telegram.org
	// TestEnv — работать с тестовой средой Telegram (запросы к /bot<token>/test/<метод>): ручная проверка оплаты Stars
	// без настоящих денег, см. docs/hub-telegram-test-checklist.md. Токен для неё выдаёт @BotFather тестовой среды.
	TestEnv bool // TELEGRAM_TEST_ENV=true

	// AdminIDs — Telegram id администраторов: им доступна команда /refund. Пусто = возвраты через бота выключены.
	AdminIDs []int64 // HUB_ADMIN_IDS (через запятую)
	// SupportContact — куда писать по оплате и возвратам (/paysupport). Требование Telegram к ботам с платежами.
	SupportContact string // HUB_SUPPORT_CONTACT
	// TermsURL — ссылка на условия оплаты (/terms). Пусто = показывается временный текст.
	TermsURL string // HUB_TERMS_URL
	// RichMessages — экраны Rich Messages (Bot API 10.1+); false — обычные текстовые сообщения.
	RichMessages bool // HUB_RICH_MESSAGES (по умолчанию true)
}

func loadConfig() (Config, error) {
	var l config.Loader
	cfg := Config{
		Name:           l.Required("BOT_NAME"),
		Token:          l.Required("BOT_TOKEN"),
		APIURL:         l.Required("API_URL"),
		ServiceToken:   l.Required("SERVICE_TOKEN"),
		RedisURL:       l.Required("REDIS_URL"),
		EventsStream:   config.Get("EVENTS_STREAM", "events"),
		HealthAddr:     config.Get("HEALTH_ADDR", ":8080"),
		TelegramURL:    config.Get("TELEGRAM_API_URL", ""),
		SupportContact: config.Get("HUB_SUPPORT_CONTACT", ""),
		TermsURL:       config.Get("HUB_TERMS_URL", ""),
		RichMessages:   config.Get("HUB_RICH_MESSAGES", "true") != "false",
	}
	if err := l.Err(); err != nil {
		return cfg, err
	}
	switch config.Get("TELEGRAM_TEST_ENV", "") {
	case "", "false", "0":
	case "true", "1":
		cfg.TestEnv = true
	default:
		return cfg, fmt.Errorf("TELEGRAM_TEST_ENV must be true or false")
	}
	ids, err := parseIDs(config.Get("HUB_ADMIN_IDS", ""))
	cfg.AdminIDs = ids
	return cfg, err
}

func parseIDs(list string) ([]int64, error) {
	var ids []int64
	for _, part := range strings.Split(list, ",") {
		part = strings.TrimSpace(part)
		if part == "" {
			continue
		}
		id, err := strconv.ParseInt(part, 10, 64)
		if err != nil || id <= 0 {
			return nil, fmt.Errorf("HUB_ADMIN_IDS: %q is not a Telegram id", part)
		}
		ids = append(ids, id)
	}
	return ids, nil
}

func (c Config) isAdmin(id int64) bool {
	for _, a := range c.AdminIDs {
		if a == id {
			return true
		}
	}
	return false
}
