package main

import (
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

// kbRows — клавиатура последнего показанного экрана по рядам: «текст|данные».
func kbRows(b *testBot) [][]string {
	var out [][]string
	for _, r := range lastKeyboard(b) {
		var row []string
		for _, bt := range r {
			row = append(row, bt.Text+"|"+bt.CallbackData)
		}
		out = append(out, row)
	}
	return out
}

func lastRow(b *testBot) []string {
	rows := kbRows(b)
	if len(rows) == 0 {
		return nil
	}
	return rows[len(rows)-1]
}

func TestWithNavAlwaysAddsBackAndMenuAtTheBottomInThatOrder(t *testing.T) {
	v := View{Text: "x", Rows: [][]Button{row(btn("Раз", actSettings)), row(btn("Два", actImport))}}
	got := withNav("ru", v, "t:7:m")
	last := got.Rows[len(got.Rows)-1]
	if len(got.Rows) != 3 || len(last) != 2 || last[0].Text != ":back: Назад" || last[0].Data != actBack || last[1].Text != ":home: Меню" || last[1].Data != actMenu {
		t.Fatalf("внизу «Назад», затем «Меню»: %+v", got.Rows)
	}
	if len(v.Rows) != 2 {
		t.Error("исходный экран не меняется")
	}
	// вернуться некуда: «Назад» ведёт в меню, но ряд тот же
	empty := withNav("ru", v, "")
	if l := empty.Rows[len(empty.Rows)-1]; l[0].Text != ":back: Назад" || l[0].Data != actMenu || l[1].Data != actMenu {
		t.Errorf("без предыдущего экрана: %+v", l)
	}
	// у экрана без рядов ряд навигации — единственный
	if one := withNav("ru", View{Text: "y"}, ""); len(one.Rows) != 1 {
		t.Errorf("%+v", one.Rows)
	}
}

func TestEveryScreenEndsWithTheNavRowAndTheMainMenuHasNone(t *testing.T) {
	b := newTestBot()
	b.press("m", 50, false)
	for _, r := range kbRows(b) {
		for _, c := range r {
			if strings.HasSuffix(c, "|"+actBack) || strings.Contains(c, "Назад") {
				t.Fatalf("у главного меню нет «Назад»: %v", kbRows(b))
			}
		}
	}
	b.api.stats = &apiclient.Stats{}
	b.api.dubList = &apiclient.DubSubscriptions{}
	for _, d := range []string{"se", "im", "bl", "st:a", "ul"} {
		b.press(d, 50, false)
		last := lastRow(b)
		if len(last) != 2 || !strings.HasPrefix(last[0], "↩️ Назад|") || last[1] != "🏠 Меню|m" {
			t.Errorf("%s: последний ряд — «Назад · Меню»: %v", d, kbRows(b))
		}
	}
}

func TestBackReturnsToThePreviousScreenStepByStep(t *testing.T) {
	b := newTestBot()
	b.api.list = &apiclient.EntryPage{Items: []apiclient.Entry{*entryFix(7, apiclient.Watching, 3, p(int32(12)))}}
	b.api.card = cardFix(7, &apiclient.EntryData{Status: apiclient.Watching, Progress: 3})
	b.api.entry = entryFix(7, apiclient.Watching, 3, p(int32(12)))
	b.press("m", 50, false)            // меню
	b.press("ls:w:r:1", 50, false)     // список
	b.press("t:7:l.w.r.1", 50, false)  // карточка
	b.press("sm:7:l.w.r.1", 50, false) // выбор статуса (экран-подменю карточки)
	texts := func() string { return b.tg.shownText() }
	if !strings.Contains(texts(), "Выберите статус") && !hasStatusPick(b) {
		t.Logf("экран выбора статуса: %q", texts())
	}
	// назад → карточка
	b.press("bk", 50, false)
	if !strings.Contains(texts(), "Врата Штейна") && !strings.Contains(lastKB(b), "dl:7:") {
		t.Fatalf("после «Назад» из выбора статуса — карточка: %q", texts())
	}
	// назад → список (с актуальными данными: список запрашивается заново)
	calls := b.api.called("DiaryList") + b.api.called("DiaryGroups")
	b.press("bk", 50, false)
	if b.api.called("DiaryList")+b.api.called("DiaryGroups") != calls+1 {
		t.Fatalf("«Назад» открывает список заново, с актуальными данными: %v", b.api.calls)
	}
	// назад → меню; стек пуст, ещё один «Назад» тоже меню
	b.press("bk", 50, false)
	if !strings.Contains(texts(), "Дневник просмотра") {
		t.Fatalf("«Назад» из списка — меню: %q", texts())
	}
	b.press("bk", 50, false)
	if !strings.Contains(texts(), "Дневник просмотра") {
		t.Errorf("пустой стек ведёт в меню: %q", texts())
	}
}

func hasStatusPick(b *testBot) bool { return strings.Contains(lastKB(b), "ss:7:") }

func TestActionsOnTheSameScreenDoNotGrowTheBackStack(t *testing.T) {
	b := newTestBot()
	b.api.card = cardFix(7, &apiclient.EntryData{Status: apiclient.Watching, Progress: 3})
	b.api.patchRes = entryFix(7, apiclient.Watching, 4, p(int32(12)))
	b.press("m", 50, false)
	b.press("t:7:m", 50, false) // карточка
	for i := 0; i < 3; i++ {
		b.press("p:7:4:m", 50, false) // «+1» несколько раз подряд: тот же экран
	}
	b.press("bk", 50, false)
	if !strings.Contains(b.tg.shownText(), "Дневник просмотра") {
		t.Fatalf("после правок на месте один «Назад» ведёт на экран перед карточкой, а не на карточку: %q", b.tg.shownText())
	}
}

func TestSearchResultsAreTheScreenBackReturnsToFromACard(t *testing.T) {
	b := newTestBot()
	b.api.search = &apiclient.SearchPage{Items: []apiclient.SearchItem{{Id: 7, Name: "Врата Штейна"}}}
	b.api.card = cardFix(7, nil)
	b.say("врата")
	b.press("t:7:s.1", 50, false)
	b.press("bk", 50, false)
	if !strings.Contains(b.tg.shownText(), "Врата") || strings.Contains(b.tg.shownText(), "Дневник просмотра") {
		t.Errorf("с карточки результата «Назад» возвращает на выдачу поиска: %q", b.tg.shownText())
	}
}

func TestCommandsStartTheBackPathAgain(t *testing.T) {
	b := newTestBot()
	b.press("se", 50, false)
	b.press("im", 50, false)
	b.say("/menu")
	b.press("se", 50, false)
	b.press("bk", 50, false)
	if !strings.Contains(b.tg.shownText(), "Дневник просмотра") {
		t.Errorf("после /menu путь назад начинается заново: %q", b.tg.shownText())
	}
}
