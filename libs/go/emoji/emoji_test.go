package emoji

import (
	"context"
	"errors"
	"strings"
	"sync"
	"testing"
	"time"
)

type memCache struct {
	mu sync.Mutex
	m  map[string]string
}

func (c *memCache) Get(_ context.Context, k string) (string, bool) {
	c.mu.Lock()
	defer c.mu.Unlock()
	v, ok := c.m[k]
	return v, ok
}

func (c *memCache) Set(_ context.Context, k, v string, _ time.Duration) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.m[k] = v
}

func pack() []Item {
	return []Item{{Emoji: "🏠", ID: "111"}, {Emoji: "⚙", ID: "222"}, {Emoji: "🏠", ID: "999"}, {Emoji: "🔔", ID: "333"}, {Emoji: "", ID: "7"}}
}

func loaded(t *testing.T) *Library {
	t.Helper()
	l := New("", func(context.Context, string) ([]Item, error) { return pack(), nil }, nil)
	if err := l.Load(context.Background()); err != nil {
		t.Fatal(err)
	}
	return l
}

func TestExpandPlainAndHTMLAndUnknownShortcodesStayUntouched(t *testing.T) {
	l := loaded(t)
	if got := l.Expand(":home: Меню", Plain); got != "🏠 Меню" {
		t.Errorf("%q", got)
	}
	if got := l.Expand(":home: Меню :settings:", HTML); got != `<tg-emoji emoji-id="111">🏠</tg-emoji> Меню <tg-emoji emoji-id="222">⚙️</tg-emoji>` {
		t.Errorf("селектор вариации не мешает поиску в наборе: %q", got)
	}
	// эмодзи, которого нет в наборе, остаётся обычным символом даже в HTML
	if got := l.Expand(":stats:", HTML); got != "📊" {
		t.Errorf("%q", got)
	}
	for _, same := range []string{"12:30:45", "Re:Zero", "a:b", ":unknown:", "::", "без двоеточий", ":Home:"} {
		if got := l.Expand(same, HTML); got != same {
			t.Errorf("%q изменилось: %q", same, got)
		}
	}
}

func TestTheFirstStickerOfASymbolWinsAndEmptyItemsAreSkipped(t *testing.T) {
	l := loaded(t)
	if l.ID("home") != "111" {
		t.Errorf("первый стикер на символ: %q", l.ID("home"))
	}
	if l.ID("unknown-name") != "" || l.Icon("stats") != "" {
		t.Error("нет имени или эмодзи в наборе — пустой id")
	}
}

func TestLeadingSplitsTheIconOffAButtonLabelOnlyWhenThePackHasIt(t *testing.T) {
	l := loaded(t)
	for in, want := range map[string][2]string{
		":home: Меню":   {"111", "Меню"},
		"🏠 Меню":        {"111", "Меню"},
		"⚙️ Настройки":  {"222", "Настройки"},
		"🔔Звонок":       {"333", "Звонок"},
		":stats: Итоги": {"", "📊 Итоги"}, // в наборе нет: остаётся символом в тексте
		"Без эмодзи":    {"", "Без эмодзи"},
	} {
		icon, rest := l.Leading(in)
		if icon != want[0] || rest != want[1] {
			t.Errorf("%q → %q, %q (ждали %v)", in, icon, rest, want)
		}
	}
}

func TestANilOrUnloadedLibraryFallsBackToPlainSymbolsEverywhere(t *testing.T) {
	var nilLib *Library
	for _, l := range []*Library{nilLib, New("", nil, nil), New("", func(context.Context, string) ([]Item, error) { return nil, errors.New("down") }, nil)} {
		if got := l.Expand(":home:", HTML); got != "🏠" {
			t.Errorf("%q", got)
		}
		if l.HTML("home") != "🏠" || l.Icon("home") != "" {
			t.Error("без набора — символ и без иконки")
		}
		if icon, rest := l.Leading(":home: Меню"); icon != "" || rest != "🏠 Меню" {
			t.Errorf("%q %q", icon, rest)
		}
	}
}

func TestLoadUsesTheCacheAfterTheFirstFetchAndKeepsTheOldSetOnFailure(t *testing.T) {
	cache := &memCache{m: map[string]string{}}
	fetches := 0
	fail := false
	fetch := func(context.Context, string) ([]Item, error) {
		fetches++
		if fail {
			return nil, errors.New("telegram is down")
		}
		return pack(), nil
	}
	a := New("tgiosicons", fetch, cache)
	// основной набор и набор переключателей: по одному обращению к Telegram на набор
	sets := len(a.sets())
	if err := a.Load(context.Background()); err != nil || fetches != sets {
		t.Fatalf("первая загрузка: err=%v fetches=%d", err, fetches)
	}
	// «рестарт»: новая библиотека берёт набор из кеша, Telegram не трогает
	fail = true
	b := New("tgiosicons", fetch, cache)
	if err := b.Load(context.Background()); err != nil || fetches != sets || b.ID("home") != "111" {
		t.Fatalf("из кеша: err=%v fetches=%d id=%q", err, fetches, b.ID("home"))
	}
	// пустой кеш и сбой Telegram: ошибка, обычные символы
	c := New("tgiosicons", fetch, &memCache{m: map[string]string{}})
	if err := c.Load(context.Background()); err == nil || c.ID("home") != "" {
		t.Errorf("сбой без кеша: %v", err)
	}
	// сбой повторной загрузки не стирает уже загруженное
	fail = false
	d := New("x", fetch, nil)
	_ = d.Load(context.Background())
	fail = true
	if err := d.Load(context.Background()); err == nil || d.ID("home") != "111" {
		t.Errorf("прежний набор остался: %v %q", err, d.ID("home"))
	}
	// испорченный кеш игнорируется
	bad := &memCache{m: map[string]string{"emoji:set:tgiosicons": "мусор без табуляции"}}
	fail = false
	e := New("tgiosicons", fetch, bad)
	if err := e.Load(context.Background()); err != nil || e.ID("home") != "111" {
		t.Errorf("испорченный кеш: %v", err)
	}
}

func TestEveryNameHasAnEmojiAndNamesAreValidShortcodes(t *testing.T) {
	seen := map[string]string{}
	for name, char := range Names {
		if char == "" || !shortcode.MatchString(":"+name+":") {
			t.Errorf("имя %q: пустой эмодзи или не шорткод", name)
		}
		// различать эмодзи надо в пределах своего набора: у переключателей он свой
		set := ExtraSets[name]
		key := set + "|" + norm(char)
		if prev, dup := seen[key]; dup && prev != name {
			t.Errorf("%q и %q — один и тот же эмодзи %q в одном наборе: набор не различит их", prev, name, char)
		}
		seen[key] = name
		if strings.ContainsAny(char, " :") {
			t.Errorf("%q: %q", name, char)
		}
	}
}

func TestRunRefreshesUntilTheContextEnds(t *testing.T) {
	var mu sync.Mutex
	calls := 0
	fetch := func(context.Context, string) ([]Item, error) {
		mu.Lock()
		calls++
		mu.Unlock()
		return pack(), nil
	}
	l := New("x", fetch, nil)
	ctx, cancel := context.WithCancel(context.Background())
	done := make(chan struct{})
	go func() { l.Run(ctx, 5*time.Millisecond, nil); close(done) }()
	time.Sleep(40 * time.Millisecond)
	cancel()
	<-done
	mu.Lock()
	defer mu.Unlock()
	if calls < 2 {
		t.Errorf("набор обновляется: %d", calls)
	}
}

// Переключатели берутся из своего набора, а не из основного: у ✅ в основном наборе другая картинка.
func TestTogglesComeFromTheirOwnSetAndLeadTheButtonLabel(t *testing.T) {
	fetch := func(_ context.Context, set string) ([]Item, error) {
		if set == "Beigeaesthetic" {
			return []Item{{Emoji: "✅", ID: "901"}, {Emoji: "❌", ID: "902"}}, nil
		}
		return []Item{{Emoji: "✅", ID: "111"}, {Emoji: "🏠", ID: "112"}}, nil
	}
	l := New("tgiosicons", fetch, nil)
	if err := l.Load(context.Background()); err != nil {
		t.Fatal(err)
	}
	if l.ID("toggle_on") != "901" || l.ID("toggle_off") != "902" || l.ID("ok") != "111" {
		t.Errorf("наборы перепутаны: on=%q off=%q ok=%q", l.ID("toggle_on"), l.ID("toggle_off"), l.ID("ok"))
	}
	if icon, rest := l.Leading(":toggle_on: Рекомендации"); icon != "901" || rest != "Рекомендации" {
		t.Errorf("иконка кнопки: %q %q", icon, rest)
	}
	if got := l.HTML("toggle_off"); got != `<tg-emoji emoji-id="902">❌</tg-emoji>` {
		t.Errorf("html: %s", got)
	}
	var nilLib *Library
	if icon, rest := nilLib.Leading(":toggle_on: X"); icon != "" || rest != "✅ X" {
		t.Errorf("без набора — символ: %q %q", icon, rest)
	}
}
