package main

import "github.com/ametas/anime-digest/libs/go/config"

// Config бота. Всё берётся из окружения; в compose каждому боту отдаются только его собственные
// BOT_TOKEN и SERVICE_TOKEN (из BOT_<NAME>_TOKEN и SERVICE_TOKEN_<NAME>). Доступа к БД у бота нет.
type Config struct {
	Name         string // BOT_NAME, например "announcer"
	Token        string // BOT_TOKEN — токен Telegram-бота
	APIURL       string // API_URL, например http://api:8080
	ServiceToken string // SERVICE_TOKEN — токен для X-Service-Token
	RedisURL     string // REDIS_URL
	EventsStream string // EVENTS_STREAM
	DomainStream string // DIARY_EVENTS_STREAM — доменный стрим дневника (уведомления о выходе озвучки)
	HealthAddr   string // HEALTH_ADDR
	TelegramURL  string // TELEGRAM_API_URL — для тестов; пусто = api.telegram.org
	RichMessages bool   // DIARY_RICH_MESSAGES — карточка настоящей таблицей Telegram (Rich Messages); false — моноширинная MarkdownV2-таблица
}

func loadConfig() (Config, error) {
	var l config.Loader
	cfg := Config{
		Name:         l.Required("BOT_NAME"),
		Token:        l.Required("BOT_TOKEN"),
		APIURL:       l.Required("API_URL"),
		ServiceToken: l.Required("SERVICE_TOKEN"),
		RedisURL:     l.Required("REDIS_URL"),
		EventsStream: config.Get("EVENTS_STREAM", "events"),
		DomainStream: config.Get("DIARY_EVENTS_STREAM", "events.diary"),
		HealthAddr:   config.Get("HEALTH_ADDR", ":8080"),
		TelegramURL:  config.Get("TELEGRAM_API_URL", ""),
		RichMessages: config.Get("DIARY_RICH_MESSAGES", "true") != "false",
	}
	return cfg, l.Err()
}
