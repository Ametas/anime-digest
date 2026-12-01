// Package botrun — общий запуск ботов: разбор общих переменных окружения, healthcheck, сигналы, клиент API,
// Telegram-клиент, консьюмеры Redis Stream и регистрация бота в хабе. Поведение запуска правится только здесь;
// боту остаётся собрать своё состояние и обработчики (см. [App]).
package botrun

import (
	"fmt"

	"github.com/ametas/anime-digest/libs/go/config"
)

// Common — переменные окружения, одинаковые у всех ботов. В compose каждому боту отдаются только его собственные
// BOT_TOKEN и SERVICE_TOKEN (из BOT_<NAME>_TOKEN и SERVICE_TOKEN_<NAME>). Доступа к БД у бота нет.
type Common struct {
	Name         string // BOT_NAME, например "announcer"
	Token        string // BOT_TOKEN — токен Telegram-бота
	APIURL       string // API_URL, например http://api:8080
	ServiceToken string // SERVICE_TOKEN — токен для X-Service-Token
	RedisURL     string // REDIS_URL
	EventsStream string // EVENTS_STREAM
	HealthAddr   string // HEALTH_ADDR
	TelegramURL  string // TELEGRAM_API_URL — для тестов; пусто = api.telegram.org
	TestEnv      bool   // TELEGRAM_TEST_ENV — тестовая среда Telegram (настоящие аккаунты и платежи там не работают)
}

// LoadCommon читает общие переменные и сообщает сразу обо всех пропущенных.
func LoadCommon() (Common, error) {
	var l config.Loader
	c := Common{
		Name:         l.Required("BOT_NAME"),
		Token:        l.Required("BOT_TOKEN"),
		APIURL:       l.Required("API_URL"),
		ServiceToken: l.Required("SERVICE_TOKEN"),
		RedisURL:     l.Required("REDIS_URL"),
		EventsStream: config.Get("EVENTS_STREAM", "events"),
		HealthAddr:   config.Get("HEALTH_ADDR", ":8080"),
		TelegramURL:  config.Get("TELEGRAM_API_URL", ""),
	}
	if err := l.Err(); err != nil {
		return c, err
	}
	switch config.Get("TELEGRAM_TEST_ENV", "") {
	case "", "false", "0":
	case "true", "1":
		c.TestEnv = true
	default:
		return c, fmt.Errorf("TELEGRAM_TEST_ENV must be true or false")
	}
	return c, nil
}
