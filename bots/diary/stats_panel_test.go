package main

import (
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

func panelStats() *apiclient.Stats {
	st := statsFix()
	st.TopGenres = []apiclient.GenreCount{{Id: 3, Name: "Драма", Count: 4}, {Id: 1, Name: "Экшен", Count: 2}}
	st.ByMonth = []apiclient.MonthPoint{{Month: "2026-10", Episodes: 0, Completed: 0}, {Month: "2026-11", Episodes: 24, Completed: 2}}
	return st
}

func TestStatsSectionsAreTablesWithBlockBarsAndDrillDownButtons(t *testing.T) {
	st := panelStats()
	// обзор: сводка, статусы кнопками с переходом в список
	o := statsView("ru", st, "o").Rich
	for _, want := range []string{"Тайтлов", "Серий", "≈ 8 ч 40 мин", "Средняя оценка", `data="sd:s:c"`, `data="sd:s:w"`} {
		if !strings.Contains(o, want) {
			t.Errorf("обзор: нет %q: %s", want, o)
		}
	}
	// оценки: «9», «7», «3» — кнопки с переходом, длиннее столбик у большего значения
	r := statsView("ru", st, "r").Rich
	for _, want := range []string{`data="sd:r:9"`, `data="sd:r:7"`, `data="sd:r:3"`, "▰▰▰▰▰▰▰▰ 2"} {
		if !strings.Contains(r, want) {
			t.Errorf("оценки: нет %q: %s", want, r)
		}
	}
	if strings.Contains(r, `data="sd:r:1"`) {
		t.Errorf("пустые оценки не показываем: %s", r)
	}
	// жанры: кнопка ведёт по id жанра
	g := statsView("ru", st, "g").Rich
	if !strings.Contains(g, `data="sd:g:3"`) || !strings.Contains(g, "▰▰▰▰▰▰▰▰ 4") || !strings.Contains(g, "▰▰▰▰ 2") {
		t.Errorf("жанры: %s", g)
	}
	// динамика: месяцы по возрастанию, у пустого месяца нет столбика
	d := statsView("ru", st, "d").Rich
	if !strings.Contains(d, "окт 2026") || !strings.Contains(d, "ноя 2026") || strings.Index(d, "окт 2026") > strings.Index(d, "ноя 2026") ||
		!strings.Contains(d, "▰▰▰▰▰▰▰▰ 24") || !strings.Contains(d, "завершено 2") {
		t.Errorf("динамика: %s", d)
	}
	// переключатели есть внутри сообщения, разделитель перед телом
	if !strings.Contains(o, "<hr>") || !strings.Contains(o, `data="sv:a:r"`) || !strings.Contains(o, `data="sv:y:o"`) || !strings.Contains(o, `data="sv:m:o"`) {
		t.Errorf("переключатели периода и раздела: %s", o)
	}
}

func TestStatsPanelRoutingAndDrillDownsReachTheListWithTheFilter(t *testing.T) {
	b := listBot()
	b.api.stats = panelStats()
	b.press("sv:y:g", 50, false)
	if len(b.api.statsPeriod) != 1 || b.api.statsPeriod[0] != apiclient.Year {
		t.Fatalf("период: %+v", b.api.statsPeriod)
	}
	b.press("sv:m:d", 50, false)
	if b.api.statsPeriod[1] != apiclient.Month {
		t.Errorf("месяц: %+v", b.api.statsPeriod)
	}
	// старая кнопка st:a открывает обзор
	b.press("st:a", 50, false)
	if b.api.statsPeriod[2] != apiclient.All {
		t.Errorf("st:a: %+v", b.api.statsPeriod)
	}
	// переход по жанру: вид списка — все статусы, по недавним, один жанр
	b.press("sd:g:3", 50, false)
	last := b.api.listViewSets[len(b.api.listViewSets)-1]
	if last.GenreId == nil || *last.GenreId != 3 || last.Status != nil || last.Rating != nil {
		t.Fatalf("жанр: %+v", last)
	}
	if c := b.api.listCalls[len(b.api.listCalls)-1]; c.Genre != 3 || c.Rating != 0 {
		t.Errorf("список открыт с жанром: %+v", c)
	}
	// по оценке и по статусу
	b.press("sd:r:9", 50, false)
	last = b.api.listViewSets[len(b.api.listViewSets)-1]
	if last.Rating == nil || *last.Rating != 9 || last.GenreId != nil {
		t.Errorf("оценка: %+v", last)
	}
	if c := b.api.listCalls[len(b.api.listCalls)-1]; c.Rating != 9 {
		t.Errorf("список открыт с оценкой: %+v", c)
	}
	b.press("sd:s:c", 50, false)
	last = b.api.listViewSets[len(b.api.listViewSets)-1]
	if last.Status == nil || *last.Status != apiclient.Completed || last.Rating != nil {
		t.Errorf("статус: %+v", last)
	}
	// испорченное не доходит до API
	n := len(b.api.listViewSets)
	for _, bad := range []string{"sd:g:x", "sd:r:0", "sd:r:11", "sd:s:z", "sd:q:1", "sv:x:o", "sv:a:z"} {
		b.press(bad, 50, false)
	}
	if len(b.api.listViewSets) != n || len(b.api.statsPeriod) != 3 {
		t.Errorf("испорченные кнопки: %d %+v", len(b.api.listViewSets), b.api.statsPeriod)
	}
}

func TestRatingFilterShowsAClearChipInTheListAndClearsIt(t *testing.T) {
	b := listBot()
	b.api.listViewState = &apiclient.ListView{Sort: apiclient.Recent, Rating: func() *int32 { r := int32(9); return &r }()}
	b.press("ls:a:r:1", 50, false)
	if got := b.api.listCalls; len(got) != 1 || got[0].Rating != 9 {
		t.Fatalf("запрос с оценкой: %+v", got)
	}
	v := listView("ru", "", "r", 1, b.api.list, &b.api.summary, listExtra{Rating: 9})
	if !strings.Contains(v.Rich, "Оценка 9 ✕") || !strings.Contains(v.Rich, `data="lq:0:a"`) {
		t.Errorf("кнопка сброса фильтра: %s", v.Rich)
	}
	b.press("lq:0:a", 50, false)
	last := b.api.listViewSets[len(b.api.listViewSets)-1]
	if last.Rating != nil {
		t.Errorf("фильтр снят: %+v", last)
	}
	n := len(b.api.listViewSets)
	b.press("lq:x", 50, false)
	b.press("lq:11", 50, false)
	if len(b.api.listViewSets) != n {
		t.Errorf("испорченное: %+v", b.api.listViewSets)
	}
}
