package emoji

import "sync"

// Закреплённые алиасы: имя из [Names] → конкретное премиум-эмодзи из присланных наборов ([TgMacIcons], [TgIOSIcons]). Закреплённый id
// не зависит от того, успел ли бот прочитать набор через getStickerSet, и от того, какое из одинаковых по символу эмодзи в наборе первое.
// Имена без алиаса ищутся в наборе по символу, как раньше ([Library.ID]).
//
// Правило выбора набора: анимированный [SetMac] — для акцентов, которые на экране встречаются по одному (подтверждение, оценка, поиск,
// настройки, озвучка, выход серии); статичный [DefaultSet] — для всего, что повторяется в строках и кнопках, чтобы экран не мельтешил.
// Номер вхождения n считается среди одинаковых символов набора с нуля, в порядке списка.
//
// Картинки выбирались по символу и смыслу: сам бот набор не видит (стикеры без доступа к Telegram не открыть), поэтому внешний вид стоит
// проверить глазами; поменять алиас — одна строка ниже.

type pin struct {
	set  string // SetMac или DefaultSet
	char string // символ набора (селектор вариации не важен)
	n    int    // номер вхождения символа в наборе, с нуля
}

var pins = map[string]pin{
	// анимированные акценты
	"ok":        {SetMac, "✅", 0},
	"star":      {SetMac, "⭐", 0},
	"search":    {SetMac, "🔎", 0},
	"settings":  {SetMac, "⚙", 0},
	"dub":       {SetMac, "🎙", 0},
	"mute":      {SetMac, "🔕", 0},
	"robot":     {SetMac, "🤖", 0},
	"eye":       {SetMac, "👁", 0},
	"clock":     {SetMac, "🕘", 0},
	"note":      {SetMac, "📝", 0},
	"fire":      {SetMac, "⚡", 0}, // в наборах нет 🔥: ближайший по смыслу — молния
	"boom":      {SetMac, "🌠", 0}, // в наборах нет 💥: падающая звезда
	"tea":       {SetMac, "🍴", 0}, // в наборах нет 🍵: еда и напитки
	"franchise": {SetMac, "📚", 0},

	// статичные: строки, кнопки, заголовки
	"home":     {DefaultSet, "🏠", 0},
	"prev":     {DefaultSet, "⬅", 0},
	"next":     {DefaultSet, "➡", 0},
	"back":     {DefaultSet, "↩", 0},
	"trash":    {DefaultSet, "🗑", 0},
	"cancel":   {DefaultSet, "❌", 0},
	"refresh":  {DefaultSet, "🔄", 0},
	"status":   {DefaultSet, "🏷", 0},
	"stats":    {DefaultSet, "📊", 0},
	"import":   {DefaultSet, "📥", 0},
	"list":     {DefaultSet, "🗂", 0},
	"notify":   {DefaultSet, "🔔", 0},
	"friends":  {DefaultSet, "👥", 0},
	"friend":   {DefaultSet, "👤", 0},
	"mail":     {DefaultSet, "💬", 0},
	"add":      {DefaultSet, "➕", 0},
	"book":     {DefaultSet, "📖", 0},
	"link":     {DefaultSet, "🔗", 0},
	"edit":     {DefaultSet, "✏", 0},
	"party":    {DefaultSet, "🎉", 0},
	"finish":   {DefaultSet, "🥇", 0}, // в наборах нет 🏁: золотая медаль
	"wait":     {DefaultSet, "⌛", 0}, // в наборах нет ⏱
	"alarm":    {DefaultSet, "⏰", 0},
	"tv":       {DefaultSet, "📺", 0},
	"popcorn":  {DefaultSet, "🎞", 0}, // в наборах нет 🍿: кино
	"sparkles": {DefaultSet, "✨", 0},
	"wave":     {DefaultSet, "👋", 0},
	"help":     {DefaultSet, "❓", 0},
	"repeat":   {DefaultSet, "🔁", 0},
	"globe":    {DefaultSet, "🌐", 0}, // в наборах нет 🌍
	"moon":     {DefaultSet, "🌙", 0},
	"web":      {DefaultSet, "🌐", 0},
	"upload":   {DefaultSet, "📤", 0},
}

var (
	pinOnce  sync.Once
	pinIDs   map[string]string
	pinAnims map[string]bool
)

func setItems(set string) []Item {
	switch set {
	case SetMac:
		return TgMacIcons
	case DefaultSet:
		return TgIOSIcons
	}
	return nil
}

// resolvePins находит id закреплённых алиасов в присланных наборах (один раз).
func resolvePins() {
	pinOnce.Do(func() {
		pinIDs, pinAnims = map[string]string{}, map[string]bool{}
		for name, p := range pins {
			if _, extra := ExtraSets[name]; extra {
				continue // имя живёт в своём наборе (переключатели)
			}
			seen := 0
			for _, it := range setItems(p.set) {
				if norm(it.Emoji) != norm(p.char) {
					continue
				}
				if seen == p.n {
					pinIDs[name], pinAnims[name] = it.ID, p.set == SetMac
					break
				}
				seen++
			}
		}
	})
}

// Pinned — идентификатор закреплённого премиум-эмодзи имени; пусто, если алиаса нет.
func Pinned(name string) string {
	resolvePins()
	return pinIDs[name]
}

// Animated — закреплённое эмодзи имени анимированное (из набора [SetMac]).
func Animated(name string) bool {
	resolvePins()
	return pinAnims[name]
}
