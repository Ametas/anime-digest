// Package i18n — минимальный каталог сообщений. Тексты лежат под ключами, а не в коде обработчиков,
// поэтому английский добавляется регистрацией второго каталога без правок логики.
package i18n

import (
	"fmt"
	"regexp"
	"slices"
	"sort"
	"strings"
	"sync"
	"time"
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

// Lang приводит код языка (`en`, `ru`, `en-US`...) к поддерживаемому.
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

// Find — сообщение только на этом языке, без запасного русского: ok=false — перевода нет. Для слов, которые по-русски приходят из API, а на других
// языках лежат в каталоге (названия ботов, функции тарифа).
func Find(lang, key string) (msg string, ok bool) {
	mu.RLock()
	defer mu.RUnlock()
	msg, ok = catalogs[lang][key]
	return msg, ok
}

// Date — дата словами языка: «02.12.2026» по-русски, «2 Dec 2026» на остальных (цифрами её читают по-разному).
func Date(lang string, t time.Time) string {
	if lang == Default {
		return t.Format("02.01.2006")
	}
	return t.Format("2 Jan 2006")
}

// Day — то же без года.
func Day(lang string, t time.Time) string {
	if lang == Default {
		return t.Format("02.01")
	}
	return t.Format("2 Jan")
}

var (
	slot     = regexp.MustCompile(`\{[a-z_]+\}`)
	cyrillic = regexp.MustCompile(`\p{Cyrillic}`)
)

// Gaps — чем каталог языка расходится с русским: нет ключа, ключ лишний, другие подстановки, русские буквы. У готового перевода список пуст, это
// проверяют тесты ботов. extra — ключи, которые так и задуманы: их не смотрим.
func Gaps(lang string, extra ...string) []string {
	mu.RLock()
	defer mu.RUnlock()
	skip := map[string]bool{}
	for _, k := range extra {
		skip[k] = true
	}
	slots := func(s string) string {
		found := slot.FindAllString(s, -1)
		sort.Strings(found)
		return strings.Join(slices.Compact(found), "")
	}
	var out []string
	for k, base := range catalogs[Default] {
		msg, ok := catalogs[lang][k]
		switch {
		case skip[k]:
		case !ok:
			out = append(out, k+": нет перевода")
		case slots(base) != slots(msg):
			out = append(out, k+": другие подстановки")
		}
	}
	for k, msg := range catalogs[lang] {
		if skip[k] {
			continue
		}
		if _, ok := catalogs[Default][k]; !ok {
			out = append(out, k+": нет в русском каталоге")
		}
		if cyrillic.MatchString(msg) {
			out = append(out, k+": русские буквы")
		}
	}
	sort.Strings(out)
	return out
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
