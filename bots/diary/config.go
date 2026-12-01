package main

import (
	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/ametas/anime-digest/libs/go/config"
	"github.com/ametas/anime-digest/libs/go/emoji"
)

// Config бота. Всё берётся из окружения; в compose каждому боту отдаются только его собственные
// BOT_TOKEN и SERVICE_TOKEN (из BOT_<NAME>_TOKEN и SERVICE_TOKEN_<NAME>). Доступа к БД у бота нет.
type Config struct {
	botrun.Common        // общие переменные ботов: имя, токены, API, Redis, основной стрим, healthcheck
	DomainStream  string // DIARY_EVENTS_STREAM — доменный стрим дневника (уведомления о выходе озвучки)
	RichMessages  bool   // DIARY_RICH_MESSAGES — карточка настоящей таблицей Telegram (Rich Messages); false — моноширинная MarkdownV2-таблица
	PremiumEmoji  bool   // DIARY_PREMIUM_EMOJI — премиум-эмодзи из набора EmojiSet (нужен доступ бота); false или сбой набора — обычные эмодзи
	EmojiSet      string // DIARY_EMOJI_SET — имя набора премиум-эмодзи, по умолчанию tgiosicons
}

// configFrom дополняет общие переменные ботов настройками дневника.
func configFrom(common botrun.Common) Config {
	return Config{
		Common:       common,
		DomainStream: config.Get("DIARY_EVENTS_STREAM", "events.diary"),
		RichMessages: config.Get("DIARY_RICH_MESSAGES", "true") != "false",
		PremiumEmoji: config.Get("DIARY_PREMIUM_EMOJI", "true") != "false",
		EmojiSet:     config.Get("DIARY_EMOJI_SET", emoji.DefaultSet),
	}
}
