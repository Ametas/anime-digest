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
	for _, r := range v.ClassicOnly { // без Rich записи — кнопки клавиатуры; в Rich — таблица (проверка ниже)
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
	// в Rich: таблица без шапки из двух колонок — название кнопкой и тип («франшиза (3)» у группы), франшиза выделена цветом
	if strings.Contains(v.Rich, "<th") || !strings.Contains(v.Rich, `data="fv:7:l.a.r.1"`) || !strings.Contains(v.Rich, ">франшиза (3)<") {
		t.Errorf("таблица списка: %s", v.Rich)
	}
	// очень длинное название сокращается из середины, подпись «франшиза» не теряется
	long := group(8, strings.Repeat("Очень длинное название франшизы ", 5), 2, 0)
	lv := groupedListView("ru", "", "r", 1, &apiclient.GroupedPage{Items: []apiclient.GroupedItem{{Franchise: long}}}, nil)
	if got := lv.ClassicOnly[0][0].Text; !strings.HasSuffix(got, "франшиза (2)") || len([]rune(got)) > 64 {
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

func franchiseFix() *apiclient.FranchiseView {
	done, watching := apiclient.Completed, apiclient.Watching
	y1, y2, y3 := int32(2024), int32(2025), int32(2026)
	p12, p4 := int32(12), int32(4)
	e12 := int32(12)
	return &apiclient.FranchiseView{
		Id: 7, Name: "Поднятие уровня в одиночку", TitlesTotal: 3,
		Titles: []apiclient.FranchiseTitle{
			{Id: 11, Name: "Сезон 1", Year: &y1, Status: &done, Progress: &p12, EpisodesTotal: &e12},
			{Id: 12, Name: "Сезон 2", Year: &y2, Status: &watching, Progress: &p4, EpisodesTotal: &e12},
			{Id: 13, Name: "Фильм", Year: &y3},
		},
	}
}

func TestFranchiseScreenShowsAllCatalogTitlesWithDiaryMarksAndCardsComeBackToIt(t *testing.T) {
	b := newTestBot()
	b.api.franchiseView = franchiseFix()
	b.press("fv:7:l.w.r.2", 50, false)
	if len(b.api.franchiseViews) != 1 || b.api.franchiseViews[0] != 7 {
		t.Fatalf("запрос экрана франшизы: %v", b.api.franchiseViews)
	}
	kb := lastKB(b)
	for _, want := range []string{
		"Сезон 1 · 2024 · Просмотрено · 12/12|t:11:v.7.l.w.r.2|success", "Сезон 2 · 2025 · Смотрю · 4/12|t:12:v.7.l.w.r.2|success",
		"Фильм · 2026 · —|t:13:v.7.l.w.r.2|", "Добавить всю франшизу|fa:7:l.w.r.2|primary", "↩️ Назад|m|",
	} {
		if !strings.Contains(kb, want) {
			t.Errorf("нет %q в\n%s", want, kb)
		}
	}
	text := b.tg.shownText()
	if !strings.Contains(text, "Поднятие уровня в одиночку") || !strings.Contains(text, "В дневнике 2 из 3 известных тайтлов") {
		t.Errorf("шапка и сводка: %q", text)
	}
	// таблица в rich: кнопки в ячейках и статус рядом
	v := franchiseDiaryView("ru", franchiseFix(), "l.w.r.2", backFranchiseView(7, "l.w.r.2"), false)
	if !strings.Contains(v.Rich, `<td colspan="3" align="center"><b>Поднятие уровня в одиночку</b></td>`) ||
		!strings.Contains(v.Rich, "<th>Название</th><th>Год</th><th>Статус</th>") || !strings.Contains(v.Rich, "Смотрю · 4/12") {
		t.Errorf("rich: %s", v.Rich)
	}
	// токены возврата: из карточки — на экран франшизы, откуда бы его ни открыли
	for token, want := range map[string]string{
		"v.7.l.w.r.2": "fv:7:l.w.r.2", "v.7.m": "fv:7:m", "v.7.c.55": "fv:7:c.55", "c.55": "t:55:m",
	} {
		if got := backCallback(token); got != want {
			t.Errorf("токен %q: %q, ожидали %q", token, got, want)
		}
	}
	for _, bad := range []string{"v.x.m", "v.7.zz", "v.7.l.zz.r.2", "v.7.l.w.q.2", "v.7.l.w.r.0", "v.7", "v.7.c.x", "c.x", "c."} {
		if got := backCallback(bad); got != actMenu {
			t.Errorf("испорченный токен %q: %q", bad, got)
		}
	}
	// ошибка API: понятный экран с возвратом, а не молчание
	b2 := newTestBot()
	b2.api.franchiseViewErr = problem("not_found", 404, nil)
	b2.press("fv:7:l.a.r.1", 50, false)
	if kb := lastKB(b2); !strings.Contains(kb, "↩️ Назад|") {
		t.Errorf("при ошибке есть возврат: %s", kb)
	}
	// испорченные кнопки не доходят до API
	for _, bad := range []string{"fv:0:l.a.r.1", "fv:7:garbage", "fv:7:l.zz.r.1", "fv:7", "fv:7:c.x", "fa:7:garbage", "fa:0:m"} {
		bb := newTestBot()
		bb.press(bad, 50, false)
		if len(bb.api.franchiseViews) != 0 || len(bb.api.addAllCalls) != 0 {
			t.Errorf("кнопка %q дошла до API", bad)
		}
	}
}

func TestTheCardOffersTheFranchiseOnlyWhenThereIsOneAndTheScreenReturnsToTheCard(t *testing.T) {
	with := cardFix(7, nil)
	fid := int64(3)
	with.Title.FranchiseId = &fid
	v := cardView("ru", cardFromTitle(with), "s.2", cardOpts{})
	if !hasData(v, "fv:3:c.7") {
		t.Errorf("кнопка «Франшиза» из карточки не в дневнике: %v", allButtons(v))
	}
	inDiary := cardFix(7, &apiclient.EntryData{Status: apiclient.Watching, Progress: 3, UpdatedAt: time.Now()})
	inDiary.Title.FranchiseId = &fid
	if v := cardView("ru", cardFromTitle(inDiary), "l.a.r.1", cardOpts{}); !hasData(v, "fv:3:c.7") {
		t.Errorf("и из карточки записи дневника: %v", allButtons(v))
	}
	for _, c := range []*apiclient.TitleCard{cardFix(7, nil)} {
		if v := cardView("ru", cardFromTitle(c), "m", cardOpts{}); strings.Contains(texts(v), "Франшиза") {
			t.Errorf("у тайтла без франшизы кнопки нет: %v", allButtons(v))
		}
	}
	// из экрана франшизы, открытого с карточки, «Назад» ведёт на эту карточку
	b := newTestBot()
	b.api.franchiseView = franchiseFix()
	b.press("fv:7:c.55", 50, false)
	if kb := lastKB(b); !strings.Contains(kb, "↩️ Назад|") || !strings.Contains(kb, "fa:7:c.55") {
		t.Errorf("возврат на карточку: %s", kb)
	}
	// запись дневника после изменения тоже несёт кнопку
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e.Title.FranchiseId = &fid
	if v := cardView("ru", cardFromEntry(e), "m", cardOpts{}); !hasData(v, "fv:3:c.7") {
		t.Errorf("карточка по записи: %v", allButtons(v))
	}
}

func TestAddWholeFranchiseShowsTheOutcomeAndRedrawsTheScreen(t *testing.T) {
	b := newTestBot()
	b.api.franchiseView = franchiseFix()
	b.api.addAllRes = &apiclient.AddAllResult{Source: "shikimori", Added: 2, Existing: 1}
	b.press("fa:7:l.a.r.1", 50, false)
	if len(b.api.addAllCalls) != 1 || b.api.addAllCalls[0] != 7 {
		t.Fatalf("запрос на добавление: %v", b.api.addAllCalls)
	}
	if len(b.api.franchiseViews) != 1 || !strings.Contains(lastKB(b), "fa:7:l.a.r.1") {
		t.Errorf("экран франшизы перерисован: %v", b.api.franchiseViews)
	}
	if toasts := b.tg.answers; len(toasts) == 0 || !strings.Contains(toasts[len(toasts)-1], "Добавлено: 2, уже было: 1.") {
		t.Errorf("итог во всплывающей подсказке: %q", b.tg.answers)
	}
	// лимит тарифа и неудачи — в тексте итога
	if got := addAllSummary("ru", &apiclient.AddAllResult{Added: 1, Existing: 0, Skipped: 2, LimitReached: true}); got != "Добавлено: 1, уже было: 0. Не удалось добавить: 2. Достигнут лимит записей тарифа." {
		t.Errorf("итог: %q", got)
	}
	// источник не знает франшизу и недоступность источника — понятные подсказки без падения
	for name, err := range map[string]error{"not_found": problem("not_found", 404, nil), "conflict": problem("conflict", 409, nil), "busy": problem("source_unavailable", 503, nil), "net": errNet} {
		bb := newTestBot()
		bb.api.franchiseView = franchiseFix()
		bb.api.addAllErr = err
		bb.press("fa:7:m", 50, false)
		got := bb.tg.answers
		if len(got) == 0 || got[len(got)-1] == "" || strings.Contains(got[len(got)-1], "Не получилось выполнить действие") {
			t.Errorf("%s: подсказка %q", name, got)
		}
	}
}

func TestGroupedListTabsCountRowsNotEntries(t *testing.T) {
	sum := &apiclient.Summary{Total: 9, GroupedTotal: 5, Counts: apiclient.StatusCounts{Watching: 6}, Grouped: apiclient.StatusCounts{Watching: 3}}
	v := groupedListView("ru", "watching", "r", 1, groupedPage(), sum)
	if !strings.Contains(v.Text, "· 3") || strings.Contains(v.Text, "· 6") {
		t.Errorf("вкладка по строкам списка: %q", v.Text)
	}
	if all := groupedListView("ru", "", "r", 1, groupedPage(), sum); !strings.Contains(all.Text, "· 5") {
		t.Errorf("«Все»: %q", all.Text)
	}
	// обычный список считает записи
	plain := listView("ru", "watching", "r", 1, &apiclient.EntryPage{}, sum)
	if !strings.Contains(plain.Text, "· 6") {
		t.Errorf("плоский список: %q", plain.Text)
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

func TestTheCardHasAPencilToSwitchTheDataSourceAndTheSourceScreenAppliesIt(t *testing.T) {
	// карточка тайтла каталога: карандаш в подписи источников; у карточки результата поиска его нет
	v := cardView("ru", cardFromTitle(cardFix(7, nil)), "s.2", cardOpts{})
	if !strings.Contains(v.Rich, `Источник: Shikimori <tg-button type="callback_data" data="so:7:s.2">Изм.</tg-button>`) {
		t.Errorf("карандаш у источников: %s", v.Rich)
	}
	if !hasData(v, "so:7:s.2") {
		t.Errorf("без Rich — обычная кнопка выбора источника: %v", allButtons(v))
	}
	src := sourceCardView("ru", sourceCard(true, nil), "s.1")
	if strings.Contains(src.Rich, "so:") {
		t.Errorf("у карточки результата поиска источник не меняется: %s", src.Rich)
	}
	// экран выбора: активный подсвечен, «Назад» ведёт на карточку
	b := twoSources()
	b.api.card = cardFix(7, nil)
	b.api.card.Title.Sources = []apiclient.TitleSource{{Code: "shikimori", Name: "Shikimori"}}
	b.api.card.Title.ChosenSource = p("shikimori") // выбор именно для этого тайтла
	b.press("so:7:s.2", 50, false)
	kb := lastKB(b)
	for _, want := range []string{"По умолчанию|sz:-:7:s.2|", "Shikimori|sz:shikimori:7:s.2|primary", "AniList|sz:anilist:7:s.2|", "↩️ Назад|"} {
		if !strings.Contains(kb, want) {
			t.Errorf("нет %q в\n%s", want, kb)
		}
	}
	if !strings.Contains(b.tg.shownText(), "Источник названий, постера и описания") {
		t.Errorf("текст экрана: %q", b.tg.shownText())
	}
	// выбор источника, у тайтла которого есть данные: сохранён для ЭТОГО тайтла (не в общих настройках), карточка перерисована, подсказки нет
	puts := len(b.api.putReqs)
	b.press("sz:shikimori:7:s.2", 50, false)
	if got := b.api.titleSrcCalls; len(got) != 1 || got[0] != "7:shikimori" {
		t.Fatalf("источник тайтла: %v", got)
	}
	if len(b.api.putReqs) != puts {
		t.Fatalf("общие настройки выбор в карточке не меняет: %+v", b.api.putReqs)
	}
	if !strings.Contains(lastKB(b), "Врата") && !strings.Contains(b.tg.shownText(), "Врата Штейна") {
		t.Errorf("карточка перерисована: %q", b.tg.shownText())
	}
	// у тайтла нет данных выбранного источника: сохранено, показаны общие, подсказка
	n := len(b.tg.answers)
	b.press("sz:anilist:7:s.2", 50, false)
	if got := b.tg.answers[len(b.tg.answers)-1]; len(b.tg.answers) == n || !strings.Contains(got, "нет данных источника «AniList»") {
		t.Errorf("подсказка: %q", b.tg.answers)
	}
	if got := b.api.titleSrcCalls; got[len(got)-1] != "7:anilist" {
		t.Errorf("источник сохранён и без данных у тайтла: %v", got)
	}
	// сброс; испорченные и недопущенные выборы до API не доходят
	b.press("sz:-:7:s.2", 50, false)
	if got := b.api.titleSrcCalls; got[len(got)-1] != "7:" {
		t.Errorf("сброс: %v", got)
	}
	calls := len(b.api.titleSrcCalls)
	for _, bad := range []string{"sz:nope:7:s.2", "sz:anilist:0:s.2", "so:0:s.2"} {
		b.press(bad, 50, false)
	}
	if len(b.api.titleSrcCalls) != calls {
		t.Error("испорченные кнопки выбора источника ничего не сохраняют")
	}
	// один источник: выбирать не из чего
	one := newTestBot()
	one.api.sources = &apiclient.SourceList{Sources: []apiclient.SourceInfo{src2("shikimori")}, DefaultSource: p("shikimori")}
	one.press("so:7:m", 50, false)
	if got := one.tg.answers; len(got) == 0 || !strings.Contains(got[len(got)-1], "только один источник") {
		t.Errorf("подсказка при одном источнике: %q", got)
	}
}

func src2(code string) apiclient.SourceInfo { return src(code, "Shikimori") }

func TestDeleteIsAlwaysTheRowRightAboveBack(t *testing.T) {
	fid := int64(3)
	c := cardFromTitle(cardFix(7, &apiclient.EntryData{Status: apiclient.Watching, Progress: 3, UpdatedAt: time.Now()}))
	c.FranchiseID, c.DubAvailable = &fid, true
	v := cardView("ru", c, "m", cardOpts{})
	var order []string
	for _, r := range v.Rows {
		order = append(order, r[0].Text)
	}
	n := len(order)
	// «Удалить» — последний ряд самой карточки; «Назад · Меню» добавляет под ним withNav (см. TestWithNavAlwaysAddsBackAndMenuAtTheBottom)
	if n < 3 || order[n-1] != ":trash: Удалить" || order[n-2] != ":friends: Другу" || order[n-3] != ":franchise: Франшиза" {
		t.Errorf("порядок рядов карточки: %v", order)
	}
	nv := withNav("ru", v, "t:1:m")
	last := nv.Rows[len(nv.Rows)-2:]
	if last[0][0].Text != ":trash: Удалить" || last[1][0].Text != ":back: Назад" || last[1][1].Text != ":home: Меню" {
		t.Errorf("«Удалить» над рядом навигации: %v", nv.Rows)
	}
}

// ---------- карточка франшизы из поиска и «только основная история» ----------

func cardFranchisePage() *apiclient.FranchisePage {
	y1, y2 := int32(2024), int32(2025)
	tv, mv := "tv", "movie"
	return &apiclient.FranchisePage{
		Source: "shikimori", Status: apiclient.SearchStatusOk, Page: 1, Name: p("Поднятие уровня в одиночку"), Total: 3, InDiary: 1, MainOnly: false, SideTotal: 2,
		YearFrom: &y1, YearTo: &y2,
		Kinds: []apiclient.KindCount{{Kind: &tv, Count: 2}, {Kind: &mv, Count: 1}},
		Items: []apiclient.SourceHit{hit("shikimori", "52299", "Сезон 1"), hit("shikimori", "58567", "Сезон 2"), hit("shikimori", "64546", "Фильм")},
	}
}

func TestFranchiseCardShowsTheSummaryAndTheAddAndCompositionButtons(t *testing.T) {
	b := franchiseBot()
	b.api.franchiseRes["shikimori:52299"] = cardFranchisePage()
	b.press("fk:shikimori:52299:2", 50, false)
	text, kb := b.tg.shownText(), lastKB(b)
	for _, want := range []string{"Поднятие уровня в одиночку", "Тайтлов: 3", "Годы: 2024–2025", "ТВ 2 · Фильм 1", "В дневнике: 1 из 3"} {
		if !strings.Contains(text, want) {
			t.Errorf("в сводке нет %q: %q", want, text)
		}
	}
	for _, want := range []string{
		"Всё в планы|fx:shikimori:52299:p:2|", "Всё в «Смотрю»|fx:shikimori:52299:w:2|", "Состав|fr:shikimori:52299:1:2|",
		"Только основная история: выкл|fm:shikimori:52299:1:2|", "Назад|",
	} {
		if !strings.Contains(kb, want) {
			t.Errorf("нет кнопки %q в %s", want, kb)
		}
	}
	if strings.Contains(text, "Скрыто") {
		t.Errorf("при выключенном фильтре скрытых нет: %q", text)
	}
}

func TestFranchiseCardWithMainOnlyShowsHiddenAndKeepsTheCardEvenForASingleTitle(t *testing.T) {
	b := franchiseBot()
	page := cardFranchisePage()
	page.MainOnly, page.Total, page.Items = true, 1, page.Items[:1]
	b.api.franchiseRes["shikimori:52299"] = page
	b.press("fk:shikimori:52299:1", 50, false)
	text, kb := b.tg.shownText(), lastKB(b)
	// один тайтл, но побочные скрыты: карточка остаётся, чтобы можно было выключить фильтр
	if !strings.Contains(text, "Скрыто побочных историй: 2") || !strings.Contains(kb, "Только основная история: вкл|fm:shikimori:52299:0:1|") {
		t.Errorf("карточка при фильтре: %q %s", text, kb)
	}
	if len(b.api.srcCardReqs) != 0 {
		t.Errorf("карточка тайтла не открывалась: %+v", b.api.srcCardReqs)
	}
}

func TestFranchiseCardOfASingleTitleOpensTheTitleCardAndEmptyOpensTheSourceCard(t *testing.T) {
	b := franchiseBot()
	b.api.srcCard = sourceCard(true, nil)
	b.api.franchiseRes["shikimori:5"] = &apiclient.FranchisePage{Source: "shikimori", Status: apiclient.SearchStatusOk, Page: 1, Total: 1, Items: []apiclient.SourceHit{hit("shikimori", "5", "Один")}}
	b.press("fk:shikimori:5:1", 50, false)
	if got := b.api.srcCardReqs; len(got) != 1 || got[0] != [2]string{"shikimori", "5"} {
		t.Errorf("единственный тайтл: %+v", got)
	}
	b2 := franchiseBot()
	b2.api.srcCard = sourceCard(true, nil)
	b2.press("fk:shikimori:777:3", 50, false)
	if got := b2.api.srcCardReqs; len(got) != 1 || got[0] != [2]string{"shikimori", "777"} {
		t.Errorf("франшизы нет: %+v", got)
	}
	for _, bad := range []string{"fk:Shiki:1:1", "fk:shikimori:x:1", "fk:shikimori:1:0", "fk:shikimori:1:y", "fk:shikimori:1"} {
		bb := franchiseBot()
		bb.press(bad, 50, false)
		if len(bb.api.franchiseCalls) != 0 {
			t.Errorf("испорченная кнопка %q не доходит до API", bad)
		}
	}
}

func TestAddingTheWholeFranchiseFromTheCardSendsTheStatusAndRedrawsTheCard(t *testing.T) {
	b := franchiseBot()
	b.api.franchiseRes["shikimori:52299"] = cardFranchisePage()
	b.api.addAllRes = &apiclient.AddAllResult{Source: "shikimori", Added: 2, Existing: 1}
	b.press("fx:shikimori:52299:w:2", 50, false)
	if got := b.api.srcAddAllCalls; len(got) != 1 || got[0] != "shikimori:52299:watching" {
		t.Fatalf("добавление состава: %+v", got)
	}
	if !strings.Contains(b.tg.shownText(), "Тайтлов: 3") {
		t.Errorf("карточка перерисована: %q", b.tg.shownText())
	}
	b.press("fx:shikimori:52299:p:2", 51, false)
	if got := b.api.srcAddAllCalls; len(got) != 2 || got[1] != "shikimori:52299:planned" {
		t.Errorf("в планы: %+v", got)
	}
	for _, bad := range []string{"fx:shikimori:52299:x:2", "fx:shikimori:52299:p:0", "fx:Shiki:1:p:1"} {
		bb := franchiseBot()
		bb.press(bad, 50, false)
		if len(bb.api.srcAddAllCalls) != 0 {
			t.Errorf("испорченная кнопка %q не доходит до API", bad)
		}
	}
	// ошибка источника — подсказка, экран не меняется
	b2 := franchiseBot()
	b2.api.franchiseRes["shikimori:52299"] = cardFranchisePage()
	b2.api.addAllErr = problem("source_unavailable", 502, nil)
	b2.press("fx:shikimori:52299:p:1", 50, false)
	if len(b2.api.franchiseCalls) != 0 {
		t.Errorf("при ошибке карточку не перерисовываем: %+v", b2.api.franchiseCalls)
	}
}

func TestMainOnlyToggleSavesTheTargetValueOnTheCardAndOnTheDiaryFranchise(t *testing.T) {
	b := franchiseBot()
	b.api.franchiseRes["shikimori:52299"] = cardFranchisePage()
	b.press("fm:shikimori:52299:1:2", 50, false)
	if !b.api.settings.MainStoryOnly {
		t.Fatalf("настройка включена: %+v", b.api.settings)
	}
	if len(b.api.putReqs) != 1 || b.api.putReqs[0].MainStoryOnly == nil || !*b.api.putReqs[0].MainStoryOnly || b.api.putReqs[0].GroupFranchises != nil {
		t.Errorf("запрос несёт только целевое значение: %+v", b.api.putReqs)
	}
	b.press("fm:shikimori:52299:0:2", 51, false)
	if b.api.settings.MainStoryOnly {
		t.Errorf("настройка выключена: %+v", b.api.settings)
	}
	// на экране франшизы дневника — то же
	b2 := franchiseBot()
	b2.api.franchiseView = franchiseFix()
	b2.press("fn:7:1:m", 50, false)
	if !b2.api.settings.MainStoryOnly || !strings.Contains(lastKB(b2), "Только основная история: вкл|fn:7:0:m|") {
		t.Errorf("тумблер на экране франшизы дневника: %+v %s", b2.api.settings, lastKB(b2))
	}
	for _, bad := range []string{"fm:shikimori:52299:2:1", "fn:7:x:m", "fn:0:1:m"} {
		bb := franchiseBot()
		bb.press(bad, 50, false)
		if len(bb.api.putReqs) != 0 {
			t.Errorf("испорченная кнопка %q не меняет настройки", bad)
		}
	}
}

func TestSettingsHaveTheMainStoryOnlySwitch(t *testing.T) {
	b := franchiseBot()
	b.press("se", 50, false)
	if !strings.Contains(b.tg.shownText(), "Во франшизах только основная история: ❌") || !strings.Contains(lastKB(b), "❌ Основная история|sf:m:1|") {
		t.Errorf("настройки: %q %s", b.tg.shownText(), lastKB(b))
	}
	b.press("sf:m:1", 50, false)
	if !b.api.settings.MainStoryOnly || !strings.Contains(lastKB(b), "✅ Основная история|sf:m:0|success") {
		t.Errorf("переключено: %+v %s", b.api.settings, lastKB(b))
	}
}

func TestDiaryFranchiseViewTellsHowManySideTitlesAreHiddenOrThatTheFilterCouldNotBeApplied(t *testing.T) {
	f := franchiseFix()
	f.MainOnly, f.Hidden = true, 3
	v := franchiseDiaryView("ru", f, "m", backFranchiseView(7, "m"), true)
	if !strings.Contains(v.Text, "Скрыто побочных тайтлов: 3.") {
		t.Errorf("сколько скрыто: %q", v.Text)
	}
	// у части тайтлов признака от источника нет (он не отвечал): отнесены по виду, и экран говорит об этом честно
	f2 := franchiseFix()
	f2.MainOnly, f2.Approximate = true, true
	v2 := franchiseDiaryView("ru", f2, "m", backFranchiseView(7, "m"), true)
	if !strings.Contains(v2.Text, "отнесена к основной истории по виду") {
		t.Errorf("приблизительный фильтр: %q", v2.Text)
	}
	// фильтр выключен — ни той, ни другой строки
	v3 := franchiseDiaryView("ru", franchiseFix(), "m", backFranchiseView(7, "m"), false)
	if strings.Contains(v3.Text, "Скрыто") || strings.Contains(v3.Text, "по виду") {
		t.Errorf("фильтр выключен: %q", v3.Text)
	}
}

func TestAfterTheChoiceTheBotAsksWhetherToRebindTheWholeFranchiseAndAppliesItOnlyOnYes(t *testing.T) {
	b := twoSources()
	b.api.card = cardFix(7, nil)
	b.api.titleSrcOffer = &apiclient.FranchiseOffer{Id: 3, Titles: 2}
	b.press("sz:anilist:7:s.2", 50, false)
	text := b.tg.shownText()
	if !strings.Contains(text, "Перепривязать к нему всю франшизу") || !strings.Contains(text, "Подходят ещё: 2 тайтлов") {
		t.Fatalf("вопрос про франшизу: %q", text)
	}
	if len(b.api.frSrcCalls) != 0 {
		t.Fatalf("без согласия франшиза не меняется: %v", b.api.frSrcCalls)
	}
	kb := lastKB(b)
	for _, want := range []string{"Да, вся франшиза|fz:3:anilist:7:s.2|primary", "Только этот тайтл|t:7:s.2|"} {
		if !strings.Contains(kb, want) {
			t.Errorf("нет %q в\n%s", want, kb)
		}
	}
	// «Только этот тайтл» — просто карточка, франшиза не тронута
	b.press("t:7:s.2", 50, false)
	if len(b.api.frSrcCalls) != 0 {
		t.Errorf("отказ ничего не применяет: %v", b.api.frSrcCalls)
	}
	// согласие: франшиза переключена, карточка перерисована, подсказка с числом
	b.press("fz:3:anilist:7:s.2", 50, false)
	if got := b.api.frSrcCalls; len(got) != 1 || got[0] != "3:anilist" {
		t.Fatalf("применение к франшизе: %v", got)
	}
	if got := b.tg.answers[len(b.tg.answers)-1]; !strings.Contains(got, "выбран у 3 тайтлов") {
		t.Errorf("итог: %q", got)
	}
	// часть тайтлов осталась без данных источника: итог говорит об этом
	b.api.frSrcMissing = 1
	b.press("fz:3:anilist:7:s.2", 50, false)
	if got := b.tg.answers[len(b.tg.answers)-1]; !strings.Contains(got, "у остальных его данных нет") {
		t.Errorf("частичный итог: %q", got)
	}
	// предложения нет (нет франшизы или нечего переключать): сразу карточка
	b2 := twoSources()
	b2.api.card = cardFix(7, nil)
	b2.press("sz:anilist:7:s.2", 50, false)
	if strings.Contains(b2.tg.shownText(), "Перепривязать") {
		t.Errorf("вопроса нет, когда предложить нечего: %q", b2.tg.shownText())
	}
	// сброс источника франшизу не предлагает даже при наличии предложения
	asked := strings.Count(b.tg.shownText(), "Перепривязать")
	b.press("sz:-:7:s.2", 50, false)
	if got := strings.Count(b.tg.shownText(), "Перепривязать"); got != asked {
		t.Errorf("при сбросе вопроса нет: было %d, стало %d", asked, got)
	}
	// испорченные и недопущенные кнопки до API не доходят
	n := len(b.api.frSrcCalls)
	for _, bad := range []string{"fz:0:anilist:7:s.2", "fz:3:nope:7:s.2", "fz:3:anilist:0:s.2"} {
		b.press(bad, 50, false)
	}
	if len(b.api.frSrcCalls) != n {
		t.Errorf("испорченные кнопки: %v", b.api.frSrcCalls)
	}
}
