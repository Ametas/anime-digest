package main

import (
	"context"
	"errors"
	"fmt"
	"strings"

	"github.com/ametas/anime-digest/libs/go/events"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

// Отчёты CSP сайта (S1, docs/web-design.md §6.5а): браузер не дал исполнить скрипт или загрузить ресурс. API сводит отчёты
// по сигнатурам и о каждой новой (не чаще 20 в час) пишет событие `moderation.csp_violation`; бот присылает его админам в топик
// модерации без кнопок. Это сигнал «где искать дыру», а не тревога о конкретном человеке: сведений о пользователе в событии нет.

const topicCSPViolation = "moderation.csp_violation"

// cspViolation — данные события: нормализованная сигнатура нарушения.
type cspViolation struct {
	Directive string `json:"directive"`
	Blocked   string `json:"blocked"`
	Section   string `json:"section"`
	Source    string `json:"source"`
	Sample    string `json:"sample"`
}

// handleCSPViolation — событие нового нарушения. Не настроенный чат или сбой Telegram — ошибка: событие останется в pending.
func (b *Bot) handleCSPViolation(ctx context.Context, ev redisconsumer.Event, env events.Envelope) error {
	var d cspViolation
	if err := env.Decode(&d); err != nil || d.Directive == "" || d.Blocked == "" {
		b.log.Warn("malformed csp event, dropped", "id", ev.ID)
		return nil
	}
	if b.chatID == 0 {
		return errors.New("MODERATION_CHAT_ID не задан: отчёт CSP ждёт настройки чата")
	}
	return b.sendToTopic(ctx, cspText(d), nil)
}

// cspText — текст для админов: что заблокировано, где и что делать. Пример кода — как есть, без разметки (сообщение без parse mode).
func cspText(d cspViolation) string {
	lines := []string{
		"Браузер заблокировал нарушение политики безопасности сайта (CSP).",
		"",
		"Директива: " + d.Directive,
		"Заблокировано: " + d.Blocked,
		"Раздел: " + d.Section,
	}
	if d.Source != "" {
		lines = append(lines, "Источник: "+d.Source)
	}
	if d.Sample != "" {
		lines = append(lines, fmt.Sprintf("Код: %q", d.Sample))
	}
	lines = append(lines, "",
		"Если это встроенный скрипт или чужой адрес на нашей странице — ищите, откуда он пришёл (данные тайтла, ссылки, наша сборка). Расширения браузера сюда не попадают. Сводка — в админке, «База и система».")
	return strings.Join(lines, "\n")
}
