package i18n

import (
	"strings"
	"testing"
	"time"
)

func TestTranslationFallbackAndParams(t *testing.T) {
	Register("ru", map[string]string{"t.hello": "Привет, {name}! Тебе {age}.", "t.only_ru": "только русский"})
	Register("en", map[string]string{"t.hello": "Hello, {name}!"})

	if got := T("ru", "t.hello", "name", "Аня", "age", 5); got != "Привет, Аня! Тебе 5." {
		t.Errorf("ru: %q", got)
	}
	if got := T("en", "t.hello", "name", "Ann"); got != "Hello, Ann!" {
		t.Errorf("en: %q", got)
	}
	if got := T("en", "t.only_ru"); got != "только русский" {
		t.Errorf("запасной язык: %q", got)
	}
	if got := T("de", "t.only_ru"); got != "только русский" {
		t.Errorf("неизвестный язык: %q", got)
	}
	if got := T("ru", "t.missing"); got != "t.missing" {
		t.Errorf("нет ключа: %q", got)
	}
}

func TestLangMapsTelegramCodes(t *testing.T) {
	Register("en", map[string]string{"t.x": "x"})
	for code, want := range map[string]string{"en": "en", "en-US": "en", "EN_gb": "en", "ru": "ru", "de": "ru", "": "ru", "uk": "ru"} {
		if got := Lang(code); got != want {
			t.Errorf("Lang(%q) = %q, want %q", code, got, want)
		}
	}
}

func TestConflictsReportsKeysRegisteredTwiceWithDifferentText(t *testing.T) {
	Register("zz", map[string]string{"a": "1", "b": "same"})
	Register("zz", map[string]string{"a": "2", "b": "same"})
	got := strings.Join(Conflicts(), ",")
	if !strings.Contains(got, "zz:a") || strings.Contains(got, "zz:b") {
		t.Errorf("конфликтует только a: %q", got)
	}
}

func TestGapsNamesEverythingWrongWithATranslation(t *testing.T) {
	Register(Default, map[string]string{"g.ok": "Привет, {name}", "g.lost": "Нет перевода", "g.slot": "Всего {n}", "g.ru": "Да", "g.team": "Своим"})
	Register("gg", map[string]string{"g.ok": "Hi, {name}", "g.slot": "Total", "g.ru": "Yes, да", "g.extra": "?"})
	got := strings.Join(Gaps("gg", "g.team"), "; ")
	for _, want := range []string{"g.lost: нет перевода", "g.slot: другие подстановки", "g.ru: русские буквы", "g.extra: нет в русском каталоге"} {
		if !strings.Contains(got, want) {
			t.Errorf("нет %q в %q", want, got)
		}
	}
	if strings.Contains(got, "g.ok") || strings.Contains(got, "g.team") {
		t.Errorf("лишнее: %q", got)
	}
}

func TestDatesFollowTheLanguage(t *testing.T) {
	at := time.Date(2026, 12, 2, 0, 0, 0, 0, time.UTC)
	if got := Date("ru", at) + " " + Day("ru", at); got != "02.12.2026 02.12" {
		t.Errorf("ru: %q", got)
	}
	if got := Date("en", at) + ", " + Day("en", at); got != "2 Dec 2026, 2 Dec" {
		t.Errorf("en: %q", got)
	}
}
