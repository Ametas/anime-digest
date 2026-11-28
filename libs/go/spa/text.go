package spa

import (
	"strings"
	"unicode/utf16"
)

// UTF16Len — длина в UTF-16 кодовых единицах: так Telegram считает лимиты текста и подписи.
func UTF16Len(s string) int { return len(utf16.Encode([]rune(s))) }

// FitText ограничивает текст `max` UTF-16 единицами, обрезая по границе руны.
func FitText(s string, max int) string {
	if UTF16Len(s) <= max {
		return s
	}
	var b strings.Builder
	n := 0
	for _, r := range s {
		w := 1
		if r > 0xFFFF {
			w = 2
		}
		if n+w > max-1 {
			break
		}
		b.WriteRune(r)
		n += w
	}
	return strings.TrimSpace(b.String()) + "…"
}

// Truncate обрезает по числу рун с многоточием.
func Truncate(s string, max int) string {
	r := []rune(strings.TrimSpace(s))
	if len(r) <= max {
		return string(r)
	}
	if max <= 1 {
		return string(r[:max])
	}
	return strings.TrimSpace(string(r[:max-1])) + "…"
}

// TruncateMiddle сокращает длинную строку из середины: начало и конец остаются (конец у названий обычно различает сезоны и части:
// «…2nd Season Part 2»), многоточие стоит посередине. Помещается в max рун; короче max — без изменений.
func TruncateMiddle(s string, max int) string {
	r := []rune(strings.TrimSpace(s))
	if len(r) <= max {
		return string(r)
	}
	if max < 9 {
		return Truncate(s, max)
	}
	tail := max * 2 / 5 // конец важнее начала: им различаются сезоны
	head := max - tail - 1
	return strings.TrimSpace(string(r[:head])) + "…" + strings.TrimSpace(string(r[len(r)-tail:]))
}

// EscapeMarkdown экранирует обычный текст для MarkdownV2: все служебные символы, которые перечисляет документация Telegram.
func EscapeMarkdown(s string) string {
	const special = "_*[]()~`>#+-=|{}.!\\"
	var b strings.Builder
	for _, r := range s {
		if strings.ContainsRune(special, r) {
			b.WriteByte('\\')
		}
		b.WriteRune(r)
	}
	return b.String()
}

// CodeBlock оформляет текст блоком кода MarkdownV2 (моноширинный шрифт): внутри экранируются только ` и \.
func CodeBlock(s string) string {
	s = strings.ReplaceAll(s, "\\", "\\\\")
	s = strings.ReplaceAll(s, "`", "\\`")
	return "```\n" + strings.TrimRight(s, "\n") + "\n```"
}

// StripMarkdown превращает текст MarkdownV2 в обычный: убирает ограждения кода и экранирующие обратные слэши.
func StripMarkdown(s string) string {
	s = strings.ReplaceAll(s, "```\n", "")
	s = strings.ReplaceAll(s, "```", "")
	var b strings.Builder
	escaped := false
	for _, r := range s {
		if !escaped && r == '\\' {
			escaped = true
			continue
		}
		escaped = false
		b.WriteRune(r)
	}
	return strings.TrimSpace(b.String())
}
