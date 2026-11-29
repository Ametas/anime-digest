package main

import (
	"strings"
	"testing"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

func diaryEntry(id int64, name string, st apiclient.Status, progress int32) apiclient.Entry {
	e := entryFix(id, st, progress, p(int32(12)))
	e.Title.Name = name
	return *e
}

func group(id int64, name string, n, done int64) *apiclient.DiaryFranchise {
	return &apiclient.DiaryFranchise{Id: id, Name: name, EntriesCount: n, CompletedCount: done, UpdatedAt: time.Now()}
}

func groupedPage() *apiclient.GroupedPage {
	solo := diaryEntry(9, "Врата Штейна", apiclient.Watching, 3)
	return &apiclient.GroupedPage{Items: []apiclient.GroupedItem{
		{Franchise: group(7, "Поднятие уровня в одиночку", 3, 1)},
		{Entry: &solo},
	}}
}

func TestGroupedListShowsAFranchiseAsOneAccentRowWithItsEntryCount(t *testing.T) {
	v := groupedListView("ru", "", "r", 1, groupedPage(), nil)
	checkScreen(t, "grouped", v, maxText)
	var franchiseBtn, entryBtn *Button
	for _, r := range v.Rows {
		for i := range r {
			switch {
			case strings.HasPrefix(r[i].Data, "fv:"):
				franchiseBtn = &r[i]
			case strings.HasPrefix(r[i].Data, "t:"):
				entryBtn = &r[i]
			}
		}
	}
	if franchiseBtn == nil || franchiseBtn.Data != "fv:7:l.a.r.1" || franchiseBtn.Style != "primary" ||
		!strings.Contains(franchiseBtn.Text, "Поднятие уровня в одиночку") || !strings.Contains(franchiseBtn.Text, "франшиза (3)") {
		t.Errorf("строка франшизы: %+v", franchiseBtn)
	}
	if entryBtn == nil || entryBtn.Data != "t:9:l.a.r.1" || entryBtn.Style != "" || !strings.Contains(entryBtn.Text, "3/12") {
		t.Errorf("обычная запись остаётся строкой с прогрессом: %+v", entryBtn)
	}
	// очень длинное название сокращается из середины, подпись «франшиза» не теряется
	long := group(8, strings.Repeat("Очень длинное название франшизы ", 5), 2, 0)
	lv := groupedListView("ru", "", "r", 1, &apiclient.GroupedPage{Items: []apiclient.GroupedItem{{Franchise: long}}}, nil)
	if got := lv.Rows[0][0].Text; !strings.HasSuffix(got, "франшиза (2)") || len([]rune(got)) > 64 {
		t.Errorf("длинное название: %q", got)
	}
}

func TestTheListUsesGroupsWhenTheSettingIsOnAndThePlainListWhenItIsOff(t *testing.T) {
	b := newTestBot()
	b.api.groups = groupedPage()
	b.api.list = &apiclient.EntryPage{}
	b.api.settings.GroupFranchises = true
	b.press("ls:a:r:1", 50, false)
	if b.api.called("DiaryGroups") != 1 || b.api.called("DiaryList") != 0 {
		t.Fatalf("группировка включена: %v", b.api.calls)
	}
	if kb := lastKB(b); !strings.Contains(kb, "fv:7:l.a.r.1") {
		t.Errorf("строка франшизы в списке: %s", kb)
	}
	b2 := newTestBot()
	b2.api.list = &apiclient.EntryPage{Items: []apiclient.Entry{diaryEntry(9, "Врата Штейна", apiclient.Watching, 3)}}
	b2.api.settings.GroupFranchises = false
	b2.press("ls:a:r:1", 50, false)
	if b2.api.called("DiaryList") != 1 || b2.api.called("DiaryGroups") != 0 {
		t.Fatalf("группировка выключена: %v", b2.api.calls)
	}
	// курсоры режимов не смешиваются: у группированного списка свой ключ
	b3 := newTestBot()
	next := "cursor-g"
	g := groupedPage()
	g.NextCursor = &next
	b3.api.groups = g
	b3.api.settings.GroupFranchises = true
	b3.press("ls:a:r:1", 50, false)
	b3.press("ls:a:r:2", 50, false)
	if len(b3.api.groupCalls) != 2 || b3.api.groupCalls[1].Cursor != "cursor-g" {
		t.Errorf("вторая страница идёт по сохранённому курсору группированного списка: %+v", b3.api.groupCalls)
	}
}

func TestFranchiseScreenListsEntriesAndCardsComeBackToIt(t *testing.T) {
	b := newTestBot()
	b.api.franchiseView = &apiclient.FranchiseView{
		Id: 7, Name: "Поднятие уровня в одиночку", TitlesTotal: 5,
		Entries: []apiclient.Entry{
			diaryEntry(11, "Сезон 1", apiclient.Completed, 12),
			diaryEntry(12, "Сезон 2", apiclient.Watching, 4),
		},
	}
	b.press("fv:7:l.w.r.2", 50, false)
	if len(b.api.franchiseViews) != 1 || b.api.franchiseViews[0] != 7 {
		t.Fatalf("запрос экрана франшизы: %v", b.api.franchiseViews)
	}
	kb := lastKB(b)
	for _, want := range []string{"Сезон 1", "t:11:v.7.w.r.2", "t:12:v.7.w.r.2", "Назад|l.w.r.2"} {
		if want == "Назад|l.w.r.2" {
			want = "Назад|ls:w:r:2"
		}
		if !strings.Contains(kb, want) {
			t.Errorf("нет %q в %s", want, kb)
		}
	}
	text := b.tg.shownText()
	if !strings.Contains(text, "Поднятие уровня в одиночку") || !strings.Contains(text, "В дневнике 2 из 5 тайтлов") {
		t.Errorf("шапка и сводка: %q", text)
	}
	// из карточки записи «Назад» ведёт на экран франшизы на тот же список
	if got := backCallback("v.7.w.r.2"); got != "fv:7:l.w.r.2" {
		t.Errorf("токен возврата в франшизу: %q", got)
	}
	for _, bad := range []string{"v.x.w.r.2", "v.7.zz.r.2", "v.7.w.q.2", "v.7.w.r.0", "v.7.w.r"} {
		if got := backCallback(bad); got != actMenu {
			t.Errorf("испорченный токен %q: %q", bad, got)
		}
	}
	// чужая или пустая франшиза: понятный экран с возвратом к списку, а не молчание
	b2 := newTestBot()
	b2.api.franchiseViewErr = problem("not_found", 404, nil)
	b2.press("fv:7:l.a.r.1", 50, false)
	if kb := lastKB(b2); !strings.Contains(kb, "ls:a:r:1") {
		t.Errorf("при ошибке есть возврат к списку: %s", kb)
	}
	// испорченные кнопки не доходят до API
	for _, bad := range []string{"fv:0:l.a.r.1", "fv:7:garbage", "fv:7:l.zz.r.1", "fv:7"} {
		bb := newTestBot()
		bb.press(bad, 50, false)
		if len(bb.api.franchiseViews) != 0 {
			t.Errorf("кнопка %q дошла до API", bad)
		}
	}
}

func TestSettingsToggleGroupingAndPickThePreferredSource(t *testing.T) {
	b := twoSources()
	b.press("sf:g:0", 50, false)
	if n := len(b.api.putReqs); n != 1 || b.api.putReqs[0].GroupFranchises == nil || *b.api.putReqs[0].GroupFranchises {
		t.Fatalf("переключатель группировки шлёт целевое значение: %+v", b.api.putReqs)
	}
	if b.api.putReqs[0].PreferredSource != nil {
		t.Errorf("источник не трогается: %+v", b.api.putReqs[0])
	}
	// выбор источника: активный подсвечен, остальные флаги сохраняются
	b.api.settings.ListPublic = true
	b.press("sr:anilist", 50, false)
	last := b.api.putReqs[len(b.api.putReqs)-1]
	if last.PreferredSource == nil || *last.PreferredSource != "anilist" || !last.ListPublic || last.GroupFranchises != nil {
		t.Fatalf("выбор источника: %+v", last)
	}
	kb := lastKB(b)
	if !strings.Contains(kb, "AniList|sr:anilist|primary") || !strings.Contains(kb, "По умолчанию|sr:-|") || strings.Contains(kb, "По умолчанию|sr:-|primary") {
		t.Errorf("активный источник подсвечен: %s", kb)
	}
	if !strings.Contains(b.tg.shownText(), "Источник названий и постеров: AniList") {
		t.Errorf("текст настроек: %q", b.tg.shownText())
	}
	// сброс на общий приоритет — пустая строка
	b.press("sr:-", 50, false)
	last = b.api.putReqs[len(b.api.putReqs)-1]
	if last.PreferredSource == nil || *last.PreferredSource != "" {
		t.Errorf("сброс шлёт пустую строку: %+v", last)
	}
	if kb := lastKB(b); !strings.Contains(kb, "По умолчанию|sr:-|primary") {
		t.Errorf("после сброса подсвечено «По умолчанию»: %s", kb)
	}
	// недопущенный источник отклоняется без запроса
	n := len(b.api.putReqs)
	b.press("sr:nope", 50, false)
	if len(b.api.putReqs) != n {
		t.Error("недопущенный источник не сохраняется")
	}
	// с одним источником выбирать не из чего: ряда нет
	one := newTestBot()
	one.api.sources = &apiclient.SourceList{Sources: []apiclient.SourceInfo{src("shikimori", "Shikimori")}, DefaultSource: p("shikimori")}
	one.press("se", 50, false)
	if strings.Contains(lastKB(one), "sr:") {
		t.Errorf("ряд источников при одном источнике: %s", lastKB(one))
	}
}

func TestCardNamesTheRealSourcesOfTheTitle(t *testing.T) {
	two := cardFix(7, nil)
	two.Title.Sources = []apiclient.TitleSource{{Code: "shikimori", Name: "Shikimori"}, {Code: "anilibria", Name: "AniLiberty"}}
	v := cardView("ru", cardFromTitle(two), "m", cardOpts{})
	if !strings.Contains(v.Rich, "Источники: Shikimori · AniLiberty") {
		t.Errorf("несколько источников: %s", v.Rich)
	}
	one := cardFix(7, nil)
	one.Title.Sources = []apiclient.TitleSource{{Code: "anilibria", Name: "AniLiberty"}}
	if v := cardView("ru", cardFromTitle(one), "m", cardOpts{}); !strings.Contains(v.Rich, "Источник: AniLiberty") || strings.Contains(v.Rich, "Shikimori") {
		t.Errorf("один источник — своё имя, а не зашитое Shikimori: %s", v.Rich)
	}
	if v := cardView("ru", cardFromTitle(cardFix(7, nil)), "m", cardOpts{}); !strings.Contains(v.Rich, "Источник: Shikimori") {
		t.Errorf("старый ответ без источников: прежняя подпись: %s", v.Rich)
	}
	// запись дневника (после «+1 серия») подписана так же
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e.Title.Sources = one.Title.Sources
	if v := cardView("ru", cardFromEntry(e), "m", cardOpts{}); !strings.Contains(v.Rich, "Источник: AniLiberty") {
		t.Errorf("запись дневника: %s", v.Rich)
	}
}
