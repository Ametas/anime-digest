// Package emoji — единое место эмодзи ботов. В коде и текстах эмодзи не пишут символом: пишут шорткод `:имя:` (см. [Names]) или зовут
// [Library.Char], [Library.HTML], [Library.Icon]. Библиотека подставляет обычный символ или, если у бота есть доступ к премиум-эмодзи
// и набор загружен, премиум-эмодзи из набора (по умолчанию `tgiosicons`): в Rich/HTML-тексте — `<tg-emoji>`, в кнопке — иконку кнопки.
//
// Идентификаторы премиум-эмодзи в коде не хранятся: набор читается через Bot API (`getStickerSet`) и кешируется в памяти и (необязательно)
// в Redis, чтобы рестарт и недоступность Telegram не оставляли экраны без эмодзи — тогда работает обычный символ.
package emoji

import (
	"context"
	"regexp"
	"sort"
	"strings"
	"sync"
	"time"
)

// DefaultSet — набор премиум-эмодзи по умолчанию.
const DefaultSet = "tgiosicons"

// Mode — во что превратить шорткод.
type Mode int

const (
	// Plain — обычный символ (классическое сообщение, подпись кнопки).
	Plain Mode = iota
	// HTML — `<tg-emoji emoji-id="…">символ</tg-emoji>`, если премиум-эмодзи известно, иначе символ (Rich Message и HTML-режим).
	HTML
)

// Names — словарь: имя → обычный эмодзи (запасной вариант и ключ поиска в наборе). Добавлять имена только здесь.
var Names = map[string]string{
	"home": "🏠", "prev": "◀️", "next": "▶️", "search": "🔎", "stats": "📊", "import": "📥", "settings": "⚙️", "list": "📋",
	"notify": "🔔", "mute": "🔕", "dub": "🎙", "friends": "👥", "friend": "👤", "mail": "📬", "add": "➕", "book": "📖", "note": "📝", "link": "🔗",
	"edit": "✏️", "ok": "✅", "star": "⭐", "party": "🎉", "finish": "🏁", "fire": "🔥", "wait": "⏱", "clock": "🕘", "alarm": "⏰",
	"tv": "📺", "popcorn": "🍿", "sparkles": "✨", "wave": "👋", "robot": "🤖", "help": "❓", "repeat": "🔁", "globe": "🌍", "moon": "🌙",
	"boom": "💥", "tea": "🍵", "web": "🌐", "upload": "📤", "eye": "👁", "toggle_on": "✅", "toggle_off": "❌",
	"back": "↩️", "trash": "🗑", "cancel": "❌", "refresh": "🔄", "franchise": "📚", "status": "🏷",
}

// ExtraSets — имена, эмодзи которых берутся не из основного набора, а из другого (имя → набор). Переключатели «включено/выключено» лежат в
// наборе Beigeaesthetic: в основном наборе у ✅ и ❌ другие картинки, поэтому поиск по символу для них идёт в своём наборе.
var ExtraSets = map[string]string{"toggle_on": "Beigeaesthetic", "toggle_off": "Beigeaesthetic"}

// Following — имена, чей эмодзи в наборе стоит сразу за эмодзи другого имени (имя → базовое имя). У переключателя «включено» нет своего символа:
// в наборе Beigeaesthetic он идёт следом за «выключено», поэтому ищется по порядку набора, а не по символу.
var Following = map[string]string{"toggle_on": "toggle_off"}

// Alternatives — запасные символы для поиска в наборе: если эмодзи основного символа в наборе нет, берётся первое найденное из этих.
// Обычный символ в сообщении остаётся основным (Names). Так «конверт» находится в наборе, где он нарисован как ✉️ или 📩, а не 📬.
var Alternatives = map[string][]string{
	"mail":   {"✉️", "📩", "📨", "📧", "💌", "📮", "📫", "📪", "📭"},
	"upload": {"⬆️", "🔼", "📲"},
}

var shortcode = regexp.MustCompile(`:([a-z][a-z0-9_]{1,24}):`)

// Item — эмодзи набора: символ, с которым оно связано, и идентификатор.
type Item struct {
	Emoji string
	ID    string
}

// Fetcher читает набор премиум-эмодзи (в боте — `getStickerSet`).
type Fetcher func(ctx context.Context, set string) ([]Item, error)

// Cache — необязательный общий кеш между рестартами (Redis).
type Cache interface {
	Get(ctx context.Context, key string) (string, bool)
	Set(ctx context.Context, key, value string, ttl time.Duration)
}

// Library — кеш набора премиум-эмодзи. Нулевой указатель допустим: все методы отдают обычные символы.
type Library struct {
	set   string
	fetch Fetcher
	cache Cache
	ttl   time.Duration

	pinned bool // использовать закреплённые алиасы ([Pinned]) вместо поиска по символу

	mu    sync.RWMutex
	ids   map[string]map[string]string // набор → (символ без селектора вариации → id)
	order map[string][]Item            // набор → все эмодзи в порядке набора (с повторами символов)
}

// WithPinned включает закреплённые алиасы: у имён из [Pinned] берётся заданный эмодзи (в том числе анимированный из [SetMac]), а не первое
// по символу в основном наборе. Алиасы работают, когда основной набор загружен: до этого и при сбое Telegram остаются обычные символы.
func (l *Library) WithPinned() *Library {
	if l != nil {
		l.pinned = true
	}
	return l
}

func (l *Library) loaded() bool {
	l.mu.RLock()
	defer l.mu.RUnlock()
	return len(l.ids[l.set]) > 0
}

// New создаёт библиотеку набора set. fetch == nil — премиум выключен (всегда обычные символы); cache == nil — только память.
func New(set string, fetch Fetcher, cache Cache) *Library {
	if set == "" {
		set = DefaultSet
	}
	return &Library{set: set, fetch: fetch, cache: cache, ttl: 24 * time.Hour, ids: map[string]map[string]string{}, order: map[string][]Item{}}
}

// norm убирает селектор вариации: набор и словарь могут писать один и тот же эмодзи по-разному («⚙» и «⚙️»).
func norm(s string) string { return strings.ReplaceAll(s, "️", "") }

// Char — обычный эмодзи по имени; неизвестное имя даёт пустую строку.
func Char(name string) string { return Names[name] }

// sets — основной набор и наборы из [ExtraSets] (без повторов).
func (l *Library) sets() []string {
	out := []string{l.set}
	seen := map[string]bool{l.set: true}
	for _, set := range ExtraSets {
		if !seen[set] {
			seen[set] = true
			out = append(out, set)
		}
	}
	sort.Strings(out[1:])
	return out
}

// Load загружает наборы: из кеша, а если там пусто — из Telegram (и кладёт в кеш). Ошибка одного набора не стирает уже загруженное
// и не мешает остальным; возвращается первая ошибка.
func (l *Library) Load(ctx context.Context) error {
	if l == nil || l.fetch == nil {
		return nil
	}
	var first error
	for _, set := range l.sets() {
		if err := l.loadSet(ctx, set); err != nil && first == nil {
			first = err
		}
	}
	return first
}

func (l *Library) loadSet(ctx context.Context, set string) error {
	key := "emoji:set2:" + set // v2: в кеше весь набор по порядку, с повторами символов
	if l.cache != nil {
		if raw, ok := l.cache.Get(ctx, key); ok && l.parse(set, raw) {
			return nil
		}
	}
	items, err := l.fetch(ctx, set)
	if err != nil {
		return err
	}
	ids := map[string]string{}
	var lines []string
	var order []Item
	for _, it := range items {
		k := norm(it.Emoji)
		if k == "" || it.ID == "" {
			continue
		}
		order = append(order, Item{Emoji: k, ID: it.ID})
		lines = append(lines, k+"\t"+it.ID)
		if _, dup := ids[k]; !dup { // первый стикер на символ
			ids[k] = it.ID
		}
	}
	l.mu.Lock()
	l.ids[set], l.order[set] = ids, order
	l.mu.Unlock()
	if l.cache != nil && len(lines) > 0 {
		l.cache.Set(ctx, key, strings.Join(lines, "\n"), l.ttl)
	}
	return nil
}

func (l *Library) parse(set, raw string) bool {
	ids := map[string]string{}
	var order []Item
	for _, line := range strings.Split(raw, "\n") {
		if k, id, ok := strings.Cut(line, "\t"); ok && k != "" && id != "" {
			order = append(order, Item{Emoji: k, ID: id})
			if _, dup := ids[k]; !dup {
				ids[k] = id
			}
		}
	}
	if len(ids) == 0 {
		return false
	}
	l.mu.Lock()
	l.ids[set], l.order[set] = ids, order
	l.mu.Unlock()
	return true
}

// Run обновляет набор раз в `every`, пока жив ctx (ошибки не страшны: остаётся прежний набор).
func (l *Library) Run(ctx context.Context, every time.Duration, onErr func(error)) {
	if l == nil || l.fetch == nil {
		return
	}
	for {
		if err := l.Load(ctx); err != nil && onErr != nil {
			onErr(err)
		}
		select {
		case <-time.After(every):
			// принудительное обновление: кеш мог устареть раньше TTL
		case <-ctx.Done():
			return
		}
	}
}

// ID — идентификатор премиум-эмодзи для имени; пусто, если набор не загружен или в нём нет такого эмодзи.
func (l *Library) ID(name string) string {
	if l == nil {
		return ""
	}
	// Закреплённый алиас (pinned.go) точнее поиска по символу; пока основной набор не загружен, эмодзи остаются обычными символами.
	if l.pinned && l.fetch != nil && l.loaded() {
		if id := Pinned(name); id != "" {
			return id
		}
	}
	set := l.set
	if extra, ok := ExtraSets[name]; ok {
		set = extra
	}
	if base, ok := Following[name]; ok {
		if id := l.following(set, l.ID(base)); id != "" {
			return id
		}
	}
	for _, char := range append([]string{Names[name]}, Alternatives[name]...) {
		if id := l.idIn(set, char); id != "" {
			return id
		}
	}
	return ""
}

// following — идентификатор эмодзи, стоящего в наборе сразу за эмодзи baseID; пусто, если базового нет или оно последнее.
func (l *Library) following(set, baseID string) string {
	if baseID == "" {
		return ""
	}
	l.mu.RLock()
	defer l.mu.RUnlock()
	items := l.order[set]
	for i, it := range items {
		if it.ID == baseID && i+1 < len(items) {
			return items[i+1].ID
		}
	}
	return ""
}

// idOfChar — идентификатор по обычному символу в основном наборе.
func (l *Library) idOfChar(char string) string {
	if l == nil {
		return ""
	}
	return l.idIn(l.set, char)
}

func (l *Library) idIn(set, char string) string {
	if char == "" {
		return ""
	}
	l.mu.RLock()
	defer l.mu.RUnlock()
	return l.ids[set][norm(char)]
}

// Icon — идентификатор для иконки кнопки (`icon_custom_emoji_id`); пусто — без иконки.
func (l *Library) Icon(name string) string { return l.ID(name) }

// HTML — эмодзи для Rich/HTML-текста по имени.
func (l *Library) HTML(name string) string {
	char := Names[name]
	if id := l.ID(name); id != "" {
		return `<tg-emoji emoji-id="` + id + `">` + char + `</tg-emoji>`
	}
	return char
}

// Expand заменяет известные шорткоды `:имя:`; неизвестные остаются как есть («12:30:45», «Re:Zero» не трогаются).
func (l *Library) Expand(s string, m Mode) string {
	if !strings.Contains(s, ":") {
		return s
	}
	return shortcode.ReplaceAllStringFunc(s, func(code string) string {
		name := code[1 : len(code)-1]
		char, ok := Names[name]
		if !ok {
			return code
		}
		if m == HTML {
			return l.HTML(name)
		}
		return char
	})
}

// Leading отделяет эмодзи в начале подписи кнопки (шорткод или обычный символ из словаря): icon — идентификатор иконки (пусто, если набора нет
// или в нём нет такого эмодзи), rest — подпись без эмодзи. Нет эмодзи в начале или нет иконки — подпись возвращается с обычным символом.
func (l *Library) Leading(text string) (icon, rest string) {
	// Шорткод в начале: иконка ищется по имени (у имени может быть свой набор), а не по символу.
	if loc := shortcode.FindStringIndex(text); loc != nil && loc[0] == 0 {
		if name := text[1 : loc[1]-1]; Names[name] != "" {
			rest = strings.TrimLeft(l.Expand(text[loc[1]:], Plain), " ")
			if id := l.ID(name); id != "" {
				return id, rest
			}
			return "", l.Expand(text, Plain)
		}
	}
	text = l.Expand(text, Plain)
	for _, char := range leadingChars() {
		if strings.HasPrefix(text, char) {
			if id := l.idOfChar(char); id != "" {
				return id, strings.TrimLeft(strings.TrimPrefix(text, char), " ")
			}
			return "", text
		}
	}
	return "", text
}

var (
	leadOnce sync.Once
	lead     []string
)

// leadingChars — эмодзи словаря от самых длинных (с селектором вариации) к коротким, чтобы «◀️» не принимали за «◀».
func leadingChars() []string {
	leadOnce.Do(func() {
		seen := map[string]bool{}
		for _, c := range Names {
			for _, v := range []string{c, norm(c)} {
				if v != "" && !seen[v] {
					seen[v] = true
					lead = append(lead, v)
				}
			}
		}
		// длинные первыми
		for i := range lead {
			for j := i + 1; j < len(lead); j++ {
				if len(lead[j]) > len(lead[i]) {
					lead[i], lead[j] = lead[j], lead[i]
				}
			}
		}
	})
	return lead
}
