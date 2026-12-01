// Package i18n — минимальный каталог сообщений. Тексты лежат под ключами, а не в коде обработчиков,
// поэтому английский добавляется регистрацией второго каталога без правок логики.
package i18n

import (
	"fmt"
	"strings"
	"sync"
)

// Default — язык по умолчанию и запасной для недостающих ключей.
const Default = "ru"

var (
	mu       sync.RWMutex
	catalogs = map[string]map[string]string{}
)

// Register добавляет (или дополняет) каталог языка. Безопасно вызывать из init разных пакетов.
func Register(lang string, msgs map[string]string) {
	mu.Lock()
	defer mu.Unlock()
	if catalogs[lang] == nil {
		catalogs[lang] = map[string]string{}
	}
	for k, v := range msgs {
		if old, dup := catalogs[lang][k]; dup && old != v {
			conflicts = append(conflicts, lang+":"+k)
		}
		catalogs[lang][k] = v
	}
}

// conflicts — ключи, которые разные файлы зарегистрировали с разным текстом: побеждает тот, чей init выполнился позже, и это тихая ошибка
// (так «принимаются» из текстов друзей молча подменялось общим «включено»).
var conflicts []string

// Conflicts возвращает такие ключи (вида `язык:ключ`); у исправного бота список пуст, это проверяют тесты бота.
func Conflicts() []string {
	mu.RLock()
	defer mu.RUnlock()
	return append([]string(nil), conflicts...)
}

// Supported — есть ли каталог для языка.
func Supported(lang string) bool {
	mu.RLock()
	defer mu.RUnlock()
	_, ok := catalogs[lang]
	return ok
}

// Lang приводит языковой код Telegram (`en`, `ru`, `en-US`...) к поддерживаемому языку.
func Lang(code string) string {
	short := strings.ToLower(code)
	if i := strings.IndexAny(short, "-_"); i > 0 {
		short = short[:i]
	}
	if Supported(short) {
		return short
	}
	return Default
}

// T возвращает сообщение по ключу. params — пары «имя, значение»: подставляются в `{имя}`.
// Нет в языке — берётся язык по умолчанию, нет и там — сам ключ (чтобы пропуск был виден в интерфейсе).
func T(lang, key string, params ...any) string {
	mu.RLock()
	msg, ok := catalogs[lang][key]
	if !ok {
		msg, ok = catalogs[Default][key]
	}
	mu.RUnlock()
	if !ok {
		return key
	}
	for i := 0; i+1 < len(params); i += 2 {
		msg = strings.ReplaceAll(msg, "{"+fmt.Sprint(params[i])+"}", fmt.Sprint(params[i+1]))
	}
	return msg
}
