package main

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/ametas/anime-digest/libs/go/config"
)

// Config бота-хаба. Токены Telegram и сервисный токен только из env самого бота.
type Config struct {
	botrun.Common // общие переменные ботов: имя, токены, API, Redis, стримы, TELEGRAM_TEST_ENV (тестовая среда: ручная проверка оплаты Stars без настоящих денег, docs/hub-telegram-test-checklist.md)

	// AdminIDs — Telegram id администраторов: им доступна команда /refund. Пусто = возвраты через бота выключены.
	AdminIDs []int64 // HUB_ADMIN_IDS (через запятую)
	// SupportContact — куда писать по оплате и возвратам (/paysupport). Требование Telegram к ботам с платежами.
	SupportContact string // HUB_SUPPORT_CONTACT
	// SupportChatID — закрытая группа с топиками, где бот заводит каждому человеку топик; 0 — поддержки через бота нет.
	SupportChatID int64 // HUB_SUPPORT_CHAT_ID
	// TermsURL — ссылка на условия оплаты (/terms). Пусто = показывается временный текст.
	TermsURL string // HUB_TERMS_URL
	// RichMessages — экраны Rich Messages (Bot API 10.1+); false — обычные текстовые сообщения.
	RichMessages bool // HUB_RICH_MESSAGES (по умолчанию true)
}

func loadConfig() (Config, error) {
	common, err := botrun.LoadCommon()
	if err != nil {
		return Config{Common: common}, err
	}
	return configFrom(common)
}

// configFrom дополняет общие переменные ботов настройками хаба.
func configFrom(common botrun.Common) (Config, error) {
	cfg := Config{
		Common:         common,
		SupportContact: config.Get("HUB_SUPPORT_CONTACT", ""),
		TermsURL:       config.Get("HUB_TERMS_URL", ""),
		RichMessages:   config.Get("HUB_RICH_MESSAGES", "true") != "false",
	}
	ids, err := parseIDs(config.Get("HUB_ADMIN_IDS", ""))
	cfg.AdminIDs = ids
	if err != nil {
		return cfg, err
	}
	cfg.SupportChatID, err = config.ChatID("HUB_SUPPORT_CHAT_ID")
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
