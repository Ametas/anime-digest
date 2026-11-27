package spa

import (
	"strings"
	"testing"
)

func TestTableAlignsMergedAndWrappedCellsOnOneGrid(t *testing.T) {
	got := Table([]int{6, 6, 14},
		[]Cell{{Text: "Поднятие уровня в одиночку", Span: 3}},
		[]Cell{{Text: "Ore dake Level Up na Ken", Span: 3}},
		[]Cell{C("TV"), C("2024"), C("вышло 5 из 12 · выходит")},
		[]Cell{{Text: "★ 8.1", Span: 2}, C("Shikimori")},
	)
	want := strings.Join([]string{
		"┌──────────────────────────────────┐",
		"│ Поднятие уровня в одиночку       │",
		"├──────────────────────────────────┤",
		"│ Ore dake Level Up na Ken         │",
		"├────────┬────────┬────────────────┤",
		"│ TV     │ 2024   │ вышло 5 из 12  │",
		"│        │        │ · выходит      │",
		"├────────┴────────┼────────────────┤",
		"│ ★ 8.1           │ Shikimori      │",
		"└─────────────────┴────────────────┘",
	}, "\n")
	// Ширина каждой линии: 1 + (6+3) + (6+3) + (14+3) = 36 знакомест.
	for i, l := range strings.Split(got, "\n") {
		if w := DisplayWidth(l); w != 36 {
			t.Errorf("строка %d шириной %d: %q", i, w, l)
		}
	}
	if got != want {
		t.Errorf("таблица:\n%s\nожидалось:\n%s", got, want)
	}
}

func TestWrapRespectsWidthLongWordsAndLineLimit(t *testing.T) {
	if got := wrap("раз два три четыре пять", 10, 0); strings.Join(got, "|") != "раз два|три четыре|пять" {
		t.Errorf("%q", got)
	}
	if got := wrap("абвгдежзийклмнопр", 5, 0); strings.Join(got, "|") != "абвгд|ежзий|клмно|пр" {
		t.Errorf("слово режется: %q", got)
	}
	got := wrap("один два три четыре пять шесть семь", 8, 2)
	if len(got) != 2 || !strings.HasSuffix(got[1], "…") || DisplayWidth(got[1]) > 8 {
		t.Errorf("лимит строк: %q", got)
	}
	if got := wrap("раз\nдва три", 10, 0); strings.Join(got, "|") != "раз|два три" {
		t.Errorf("явный перенос строки: %q", got)
	}
	if got := wrap("", 5, 0); len(got) != 1 {
		t.Errorf("пустой текст — одна пустая строка: %q", got)
	}
}

func TestDisplayWidthCountsWideAndCombiningRunes(t *testing.T) {
	cases := map[string]int{"abc": 3, "Абв": 3, "進撃": 4, "★": 1, "😀": 2, "é": 1}
	for in, want := range cases {
		if got := DisplayWidth(in); got != want {
			t.Errorf("%q: %d, ожидалось %d", in, got, want)
		}
	}
}

func TestTableWithJapaneseTextKeepsLinesEqualWidth(t *testing.T) {
	got := Table([]int{10, 10}, []Cell{{Text: "進撃の巨人 The Final Season", Span: 2}}, []Cell{C("TV"), C("2020")})
	for i, l := range strings.Split(got, "\n") {
		if w := DisplayWidth(l); w != DisplayWidth(strings.Split(got, "\n")[0]) {
			t.Errorf("строка %d: ширина %d: %q", i, w, l)
		}
	}
}
