package main

import (
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

func facetsFix() *apiclient.DiaryFacets {
	return &apiclient.DiaryFacets{Total: 7, Genres: []apiclient.GenreFacet{
		{Id: 1, Name: "Экшен", Count: 5}, {Id: 2, Name: "Драма", Count: 3}, {Id: 3, Name: "Комедия", Count: 2}, {Id: 4, Name: "Фэнтези", Count: 1},
	}}
}

func listBot() *testBot {
	b := newTestBot()
	b.api.list = &apiclient.EntryPage{Items: []apiclient.Entry{*entryFix(7, apiclient.Completed, 24, p(int32(24)))}}
	b.api.facets = facetsFix()
	b.api.summary = apiclient.Summary{Counts: apiclient.StatusCounts{Watching: 2, Planned: 1, Completed: 3}, Total: 6}
	return b
}

func TestTheActiveTabIsGreenNotDotted(t *testing.T) {
	b := listBot()
	b.press("ls:c:r:1", 50, false)
	kb := lastKB(b)
	if !strings.Contains(kb, "Просмотрено|ls:c:r:1|success") || strings.Contains(kb, "●") {
		t.Errorf("активная вкладка зелёная, без точки: %s", kb)
	}
	if !strings.Contains(kb, "Все|ls:a:r:1|") || strings.Contains(kb, "Смотрю|ls:w:r:1|success") {
		t.Errorf("остальные вкладки обычные: %s", kb)
	}
}

func TestGenreChipsCarryCountsAndSortSitsBehindADivider(t *testing.T) {
	b := listBot()
	b.press("ls:c:r:1", 50, false)
	v := listView("ru", "completed", "r", 1, b.api.list, &b.api.summary, listExtra{Facets: facetsFix()})
	for _, want := range []string{"Все жанры (7)", "Экшен (5)", "Драма (3)", "Комедия (2)", "Фэнтези (1)", "lg:0", "lg:1", "lg:4"} {
		if !strings.Contains(v.Rich, want) {
			t.Errorf("в фильтрах нет %q: %s", want, v.Rich)
		}
	}
	iDivider := strings.Index(v.Rich, "<hr")
	iGenres, iSort := strings.Index(v.Rich, "lg:1"), strings.Index(v.Rich, "По названию")
	if iDivider < 0 || !(iGenres < iDivider && iDivider < iSort) {
		t.Errorf("жанры, разделитель, затем сортировка: %s", v.Rich)
	}
	// текстовой шапки в сообщении нет: ни заголовка, ни обзора по статусам
	for _, bad := range []string{"Просмотрено · 3", "по недавним", "Всего в дневнике", "Смотрю 2"} {
		if strings.Contains(v.Rich, bad) {
			t.Errorf("шапки быть не должно (%q): %s", bad, v.Rich)
		}
	}
}

func TestSelectedGenreAndSortAreGreenAndTheListIsFilteredByTheGenre(t *testing.T) {
	b := listBot()
	b.api.listViewState = &apiclient.ListView{Sort: apiclient.Name, GenreId: p(int64(2))}
	b.press("ls:a:n:1", 50, false)
	if got := b.api.listCalls; len(got) != 1 || got[0].Genre != 2 || got[0].Sort != apiclient.Name {
		t.Fatalf("запрос идёт с сохранённым жанром: %+v", got)
	}
	v := listView("ru", "", "n", 1, b.api.list, &b.api.summary, listExtra{Genre: 2, Facets: facetsFix()})
	if !strings.Contains(v.Rich, "жанр: Драма") && !strings.Contains(v.Text, "жанр: Драма") {
		t.Errorf("выбранный жанр назван: %q", v.Text)
	}
	var greens []string
	for _, r := range v.Inline {
		for _, bt := range r {
			if bt.Style == styleSuccess {
				greens = append(greens, bt.Text)
			}
		}
	}
	if strings.Join(greens, "|") != "Драма (3)|По названию" {
		t.Errorf("зелёные: активный жанр и активная сортировка: %v", greens)
	}
	// счёт в заголовке — по выбранному жанру
	if !strings.Contains(v.Text, "Все · 3") {
		t.Errorf("число тайтлов в жанре: %q", v.Text)
	}
}

func TestGenreChoiceIsRememberedByTheApiAndResetByAllGenres(t *testing.T) {
	b := listBot()
	b.press("lg:2", 50, false)
	if got := b.api.listViewSets; len(got) == 0 || got[0].GenreId == nil || *got[0].GenreId != 2 {
		t.Fatalf("жанр запомнен в API: %+v", got)
	}
	if got := b.api.listCalls; len(got) != 1 || got[0].Genre != 2 {
		t.Errorf("список показан с жанром: %+v", got)
	}
	b.press("lg:0", 50, false)
	last := b.api.listViewSets[len(b.api.listViewSets)-1]
	if last.GenreId != nil {
		t.Errorf("«Все жанры» сбрасывает: %+v", last)
	}
	// испорченное значение не доходит до API
	n := len(b.api.listViewSets)
	b.press("lg:x", 50, false)
	b.press("lg:-1", 50, false)
	if len(b.api.listViewSets) != n {
		t.Errorf("испорченные кнопки: %+v", b.api.listViewSets)
	}
}

func TestTabAndSortAreRememberedAndTheMainButtonOpensTheRememberedList(t *testing.T) {
	b := listBot()
	b.press("ls:w:n:1", 50, false)
	got := b.api.listViewSets
	if len(got) != 1 || got[0].Status == nil || *got[0].Status != apiclient.Watching || got[0].Sort != apiclient.Name {
		t.Fatalf("вкладка и сортировка запомнены: %+v", got)
	}
	// повторный показ того же вида ничего не пишет
	b.press("ls:w:n:1", 50, false)
	if len(b.api.listViewSets) != 1 {
		t.Errorf("то же самое повторно не сохраняем: %+v", b.api.listViewSets)
	}
	// «Мой дневник» с главной открывает ровно этот вид
	b.api.listCalls = nil
	b.press("lm", 50, false)
	if c := b.api.listCalls; len(c) != 1 || c[0].Status != "watching" || c[0].Sort != apiclient.Name {
		t.Errorf("открыт запомненный список: %+v", c)
	}
}

func TestListTableHasTwoColumnsNameAndKindAndItsPagerNeverDisappears(t *testing.T) {
	tv := "tv"
	e := entryFix(7, apiclient.Completed, 24, p(int32(24)))
	e.Title.Kind = &tv
	v := listView("ru", "", "r", 2, &apiclient.EntryPage{Items: []apiclient.Entry{*e}}, nil, listExtra{})
	table := v.Rich[strings.Index(v.Rich, "<table"):strings.Index(v.Rich, "</table>")]
	if strings.Count(table, "<tr>") != 1 || strings.Count(table, "<td") != 2 || strings.Contains(table, "<th") {
		t.Errorf("таблица без шапки из двух колонок: %s", table)
	}
	if !strings.Contains(table, `data="t:7:l.a.r.2"`) || !strings.Contains(table, ">ТВ<") {
		t.Errorf("название кнопкой, тип текстом: %s", table)
	}
	// страницы под таблицей: на второй странице «назад» живая, «вперёд» — квадрат
	after := v.Rich[strings.Index(v.Rich, "</table>"):]
	if !strings.Contains(after, `data="ls:a:r:1">◂`) || !strings.Contains(after, `data="nop">■`) || strings.Contains(after, "▸") {
		t.Errorf("страницы: %s", after)
	}
}
