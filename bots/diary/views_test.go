package main

import (
	"strconv"
	"strings"
	"testing"
	"unicode/utf8"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// allButtons — все кнопки экрана.
func allButtons(v View) []Button {
	var out []Button
	for _, r := range append(append(append([][]Button{}, v.Inline...), v.ClassicOnly...), v.Rows...) {
		out = append(out, r...)
	}
	return out
}

func texts(v View) string {
	var parts []string
	parts = append(parts, v.Text)
	for _, b := range allButtons(v) {
		parts = append(parts, b.Text)
	}
	return strings.Join(parts, "\n")
}

func hasData(v View, data string) bool {
	for _, b := range allButtons(v) {
		if b.Data == data {
			return true
		}
	}
	return false
}

// checkScreen: ограничения Telegram и отсутствие «сырых» ключей каталога текстов.
func checkScreen(t *testing.T, name string, v View, limit int) {
	t.Helper()
	if spa.UTF16Len(shown(v)) > limit {
		t.Errorf("%s: текст %d > %d (UTF-16)", name, spa.UTF16Len(shown(v)), limit)
	}
	if v.Markdown {
		if spa.UTF16Len(v.Text) > limit {
			t.Errorf("%s: текст с разметкой %d > %d: его нельзя резать посреди разметки", name, spa.UTF16Len(v.Text), limit)
		}
		if v.Plain == "" {
			t.Errorf("%s: у экрана с разметкой нет запасного текста без неё", name)
		}
		if bad := unescapedReserved(v.Text); bad != "" {
			t.Errorf("%s: в MarkdownV2 не экранировано %q (Telegram отклонит разметку)", name, bad)
		}
	}
	for _, b := range allButtons(v) {
		if len(b.Data) > maxCallbackData {
			t.Errorf("%s: callback_data %q длиннее 64 байт", name, b.Data)
		}
		if b.Data == "" && b.URL == "" {
			t.Errorf("%s: кнопка %q без действия", name, b.Text)
		}
		if b.Text == "" || strings.Contains(b.Text, "diary.") {
			t.Errorf("%s: плохой текст кнопки %q", name, b.Text)
		}
		if b.Data != "" {
			if _, ok := parseCallback(b.Data); !ok {
				t.Errorf("%s: кнопка %q ведёт на неразбираемые данные %q", name, b.Text, b.Data)
			}
		}
	}
	if strings.Contains(shown(v), "diary.") {
		t.Errorf("%s: в тексте сырой ключ: %q", name, shown(v))
	}
}

func TestMenuShowsCountsLimitAndOneTapLists(t *testing.T) {
	sum := apiclient.Summary{Counts: apiclient.StatusCounts{Watching: 2, Planned: 1, Completed: 3}, Total: 6, Used: 6, Limit: p(int64(300))}
	v := menuView("ru", &sum)
	checkScreen(t, "menu", v, maxText)
	// счётчики по статусам — в тексте, а список открывается одной кнопкой «Мой дневник» (вкладки и фильтры — на экране списка)
	for _, want := range []string{"Всего: 6", "занято 6 из 300", "Смотрю 2", "Запланировано 1", "Просмотрено 3", "Мой дневник (6)", "Поиск"} {
		if !strings.Contains(texts(v), want) {
			t.Errorf("в меню нет %q:\n%s", want, texts(v))
		}
	}
	if !hasData(v, "lm") || !hasData(v, "sq") || hasData(v, "ls:w:r:1") {
		t.Error("список открывается одной кнопкой по памяти, поиск — одним касанием, отдельных кнопок статусов на главной нет")
	}
	// без лимита (Pro) и пустой дневник
	empty := menuView("ru", &apiclient.Summary{})
	if !strings.Contains(empty.Text, "Пока пусто") || strings.Contains(empty.Text, "занято") {
		t.Errorf("пустое меню: %q", empty.Text)
	}
	// без сводки (API недоступен) меню всё равно открывается и позволяет искать
	if v := menuView("ru", nil); !hasData(v, "sq") {
		t.Error("меню без сводки должно содержать поиск")
	}
}

func TestProgressBarHasTenCellsAndHandlesUnknownTotal(t *testing.T) {
	cases := []struct {
		progress int32
		total    *int32
		want     string
	}{
		{0, p(int32(24)), "▱▱▱▱▱▱▱▱▱▱ 0 / 24"},
		{14, p(int32(24)), "▰▰▰▰▰▰▱▱▱▱ 14 / 24"},
		{24, p(int32(24)), "▰▰▰▰▰▰▰▰▰▰ 24 / 24"},
		{1, p(int32(1000)), "▰▱▱▱▱▱▱▱▱▱ 1 / 1000"},
		{14, nil, "▱▱▱▱▱▱▱▱▱▱ 14 / ?"},
		{5, p(int32(0)), "▱▱▱▱▱▱▱▱▱▱ 5 / ?"},
		{30, p(int32(24)), "▰▰▰▰▰▰▰▰▰▰ 30 / 24"},
	}
	for _, c := range cases {
		got := progressBar(c.progress, c.total)
		if got != c.want {
			t.Errorf("progressBar(%d) = %q, want %q", c.progress, got, c.want)
		}
		if n := strings.Count(got, "▰") + strings.Count(got, "▱"); n != 10 {
			t.Errorf("%q: делений %d", got, n)
		}
	}
}

func TestCardOfAnEntryShowsStatusProgressRatingAndActions(t *testing.T) {
	e := entryFix(7, apiclient.Watching, 14, p(int32(24)))
	e.Rating = p(int32(8))
	e.Note = p("очень понравилось")
	v := cardView("ru", cardFromEntry(e), backList("watching", "r", 2), cardOpts{})
	checkScreen(t, "card", v, maxCaption)
	for _, want := range []string{"Врата Штейна", "(orig)", "ТВ", "2020", "24 эп.", "вышел", "★ 8.5", "Статус: Смотрю", "▰▰▰▰▰▰▱▱▱▱ 14 / 24", "Моя оценка: 8 / 10", "очень понравилось"} {
		if !strings.Contains(shown(v), want) {
			t.Errorf("в карточке нет %q:\n%s", want, shown(v))
		}
	}
	// «+1» несёт целевой прогресс (текущий + 1), а не «прибавь»
	if !hasData(v, "p:7:15:l.w.r.2") {
		t.Errorf("кнопка +1 должна нести цель 15: %v", allButtons(v))
	}
	for _, d := range []string{"sm:7:l.w.r.2", "rm:7:l.w.r.2", "nt:7:l.w.r.2", "dl:7:l.w.r.2"} {
		if !hasData(v, d) {
			t.Errorf("нет кнопки %q", d)
		}
	}
	if v.Poster == "" || v.TitleID != 7 {
		t.Error("постер передаётся обработчику")
	}
}

func TestCardOfANewTitleOffersToAddAndHidesDiaryFields(t *testing.T) {
	v := cardView("ru", cardFromTitle(cardFix(7, nil)), backSearch(1), cardOpts{})
	checkScreen(t, "card-new", v, maxCaption)
	if strings.Contains(shown(v), "Статус:") || strings.Contains(shown(v), "Прогресс") {
		t.Errorf("у тайтла не из дневника нет статуса и прогресса:\n%s", shown(v))
	}
	if !hasData(v, "a:7:p:s.1") || !hasData(v, "a:7:w:s.1") {
		t.Errorf("кнопки добавления: %v", allButtons(v))
	}
	if hasData(v, "p:7:1:s.1") {
		t.Error("+1 для тайтла не из дневника не показывается")
	}
}

func TestProgressUnknownTotalShowsQuestionMarkAndNoCap(t *testing.T) {
	e := entryFix(9, apiclient.Watching, 1180, nil)
	e.Title.ReleaseStatus, e.Title.EpisodesAired = "ongoing", 1180
	v := cardView("ru", cardFromEntry(e), "m", cardOpts{})
	if !strings.Contains(shown(v), "1180 / ?") || !strings.Contains(shown(v), "вышло 1180") {
		t.Errorf("%s", shown(v))
	}
	if !hasData(v, "p:9:1181:m") {
		t.Error("для идущего без числа серий «+1» остаётся: потолок проверит API")
	}
}

func TestLastEpisodeHasNoPlusOneButton(t *testing.T) {
	v := cardView("ru", cardFromEntry(entryFix(7, apiclient.Completed, 24, p(int32(24)))), "m", cardOpts{})
	if hasData(v, "p:7:25:m") {
		t.Errorf("после последней серии «+1» не нужен: %v", allButtons(v))
	}
	if !hasData(v, "p:7:23:m") {
		t.Error("«−1 серия» остаётся: можно вернуться на серию назад")
	}
}

func TestCompletionScreenCongratulatesAndOffersTheRatingGrid(t *testing.T) {
	e := entryFix(7, apiclient.Completed, 24, p(int32(24)))
	e.CompletedNow = true
	v := cardView("ru", cardFromEntry(e), "m", cardOpts{JustCompleted: true})
	checkScreen(t, "completed", v, maxCaption)
	if !strings.Contains(shown(v), "Досмотрели") {
		t.Errorf("нет поздравления: %s", shown(v))
	}
	for n := 1; n <= 10; n++ {
		if !hasData(v, "rs:7:"+itoa(n)+":m") {
			t.Errorf("нет кнопки оценки %d", n)
		}
	}
	if !hasData(v, "t:7:m") {
		t.Error("оценку можно пропустить")
	}
	if hasData(v, "rs:7:0:m") {
		t.Error("снимать нечего: оценки нет")
	}
	// с оценкой появляется «снять»
	e.Rating = p(int32(9))
	if v := ratingView("ru", cardFromEntry(e), "m"); !hasData(v, "rs:7:0:m") {
		t.Error("при наличии оценки есть кнопка «Снять оценку»")
	}
}

func itoa(n int) string { return strconv.Itoa(n) }

func TestExtremelyLongNamesAndNotesStayWithinTelegramLimits(t *testing.T) {
	long := strings.Repeat("Очень длинное название 😀 ", 300)
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e.Title.Name, e.Title.NameOrig = long, long+"x"
	e.Note = p(strings.Repeat("заметка 😀 ", 400))
	e.Rating = p(int32(7))
	for name, v := range map[string]View{
		"card":   cardView("ru", cardFromEntry(e), backList("watching", "n", 99999), cardOpts{}),
		"done":   cardView("ru", cardFromEntry(e), "m", cardOpts{JustCompleted: true}),
		"status": statusView("ru", cardFromEntry(e), "m"),
		"rating": ratingView("ru", cardFromEntry(e), "m"),
		"delete": confirmView("ru", "diary.confirm_delete", cardFromEntry(e), "diary.btn_yes_delete", actDelYes, "m"),
		"note":   notePromptView("ru", cardFromEntry(e), "m"),
	} {
		limit := maxCaption
		if name == "note" {
			limit = maxText
		}
		checkScreen(t, name, v, limit)
		if !utf8.ValidString(shown(v)) {
			t.Errorf("%s: текст не валидный UTF-8 (обрезка посреди руны)", name)
		}
	}
	// кнопки списка и поиска тоже короткие
	page := &apiclient.EntryPage{Items: []apiclient.Entry{*e}}
	lv := listView("ru", "watching", "r", 1, page, nil)
	checkScreen(t, "list", lv, maxText)
	for _, b := range allButtons(lv) {
		if utf8.RuneCountInString(b.Text) > 60 {
			t.Errorf("кнопка длиннее 60 символов: %q", b.Text)
		}
	}
	sr := searchResultsView("ru", long, &apiclient.SearchPage{Items: []apiclient.SearchItem{{Id: 1, Name: long, ReleaseStatus: "released"}}}, 1)
	checkScreen(t, "search", sr, maxText)
}

func TestCardWithoutPosterIsStillAFullTextCard(t *testing.T) {
	c := cardFix(7, nil)
	c.Title.PosterUrl = nil
	v := cardView("ru", cardFromTitle(c), "m", cardOpts{})
	if v.Poster != "" {
		t.Error("без постера Poster пуст: обработчик покажет текстовую карточку")
	}
	if !strings.Contains(shown(v), "Врата Штейна") || len(v.Rows) == 0 {
		t.Error("текстовая карточка должна быть полной")
	}
}

func TestListScreenHasEightRowsTabsSortAndPager(t *testing.T) {
	var items []apiclient.Entry
	for i := 0; i < 8; i++ {
		items = append(items, *entryFix(int64(100+i), apiclient.Watching, int32(i), p(int32(12))))
	}
	page := &apiclient.EntryPage{Items: items, NextCursor: p("cur")}
	sum := &apiclient.Summary{Total: 20, Counts: apiclient.StatusCounts{Watching: 12}}
	v := listView("ru", "watching", "r", 2, page, sum)
	checkScreen(t, "list", v, maxText)
	n := 0
	for _, b := range allButtons(v) {
		if strings.HasPrefix(b.Data, "t:") {
			n++
			if !strings.HasSuffix(b.Data, ":l.w.r.2") {
				t.Errorf("карточка из списка помнит, куда вернуться: %s", b.Data)
			}
		}
	}
	if n != 8 {
		t.Errorf("записей на странице %d, нужно 8", n)
	}
	for _, d := range []string{"ls:w:r:1", "ls:w:r:3", "ls:w:n:1", "ls:a:r:1", "ls:p:r:1", "ls:c:r:1", "ls:h:r:1", "ls:d:r:1"} {
		if !hasData(v, d) {
			t.Errorf("нет кнопки %q (пагинация, сортировка, вкладки)", d)
		}
	}
	// шапки в сообщении нет, записи — таблица без шапки из двух колонок
	if strings.Contains(v.Rich, "Смотрю · 12") || strings.Contains(v.Rich, "<th") || strings.Count(v.Rich, "<tr>") != 8 {
		t.Errorf("таблица без шапки: %s", v.Rich)
	}
	// последняя страница: «вперёд» нет; первая: «назад» нет
	last := listView("ru", "watching", "r", 3, &apiclient.EntryPage{Items: items[:2]}, sum)
	if hasData(last, "ls:w:r:4") || !hasData(last, "ls:w:r:2") {
		t.Error("на последней странице есть только «назад»")
	}
	// страницы не пропадают: единственная страница — «■ 1 ■», стрелок нет
	first := listView("ru", "watching", "r", 1, &apiclient.EntryPage{Items: items[:2]}, sum)
	if !strings.Contains(first.Rich, `data="nop">■</tg-button><tg-button type="callback_data" data="ls:w:r:1">1</tg-button><tg-button type="callback_data" data="nop">■`) {
		t.Errorf("страницы без стрелок: %s", first.Rich)
	}
	for _, b := range allButtons(first) {
		if b.Text == pagePrevArrow || b.Text == pageNextArrow {
			t.Errorf("единственная страница без стрелок: %v", b)
		}
	}
	empty := listView("ru", "", "n", 1, &apiclient.EntryPage{}, &apiclient.Summary{})
	if !strings.Contains(empty.Text, "ничего нет") || !strings.Contains(empty.Rich, "ничего нет") {
		t.Errorf("пустой список: %q", empty.Text)
	}
}

func TestSearchResultsShowNameKindYearAndMarkOwnedTitlesWithAGreenButton(t *testing.T) {
	page := &apiclient.SearchPage{
		Items: []apiclient.SearchItem{
			{Id: 1, Name: "Атака титанов", Kind: p("tv"), Year: p(int32(2013)), ReleaseStatus: "released"},
			{Id: 2, Name: "Атака титанов: Финал", Kind: p("movie"), ReleaseStatus: "released", InDiary: p(apiclient.Completed)},
		},
		HasMore: true,
	}
	v := searchResultsView("ru", "атака", page, 1)
	checkScreen(t, "search", v, maxText)
	got := texts(v)
	for _, want := range []string{"Атака титанов · ТВ-сериал · 2013", "Атака титанов: Финал · Фильм", "атака"} {
		if !strings.Contains(got, want) {
			t.Errorf("нет %q:\n%s", want, got)
		}
	}
	if !hasData(v, "t:1:s.1") || !hasData(v, "sp:2") {
		t.Errorf("карточка помнит поиск, есть следующая страница: %v", allButtons(v))
	}
	// уже в дневнике — зелёная кнопка, без галочки в тексте
	for _, b := range allButtons(v) {
		owned := strings.HasPrefix(b.Data, "t:2:")
		if owned != (b.Style == "success") || strings.Contains(b.Text, "✓") {
			t.Errorf("кнопка %q: стиль %q, галочка не нужна", b.Text, b.Style)
		}
	}
	empty := searchResultsView("ru", "ъъъ", &apiclient.SearchPage{}, 1)
	if !strings.Contains(empty.Text, "ничего не нашлось") || !hasData(empty, "sq") {
		t.Errorf("пустой поиск: %q", empty.Text)
	}
}

func TestStatusPickerMarksTheCurrentStatusAndOffersAllFive(t *testing.T) {
	v := statusView("ru", cardFromEntry(entryFix(7, apiclient.OnHold, 3, p(int32(12)))), "m")
	checkScreen(t, "status", v, maxCaption)
	for _, c := range []string{"w", "p", "c", "h", "d"} {
		if !hasData(v, "ss:7:"+c+":m") {
			t.Errorf("нет статуса %s", c)
		}
	}
	var primary []string
	for _, b := range allButtons(v) {
		if b.Style == "primary" {
			primary = append(primary, b.Text)
		}
		if strings.Contains(b.Text, "●") {
			t.Errorf("текущий статус отмечается цветом, а не значком: %q", b.Text)
		}
	}
	if len(primary) != 1 || primary[0] != "Отложено" {
		t.Errorf("синей должна быть одна кнопка — текущий статус: %v", primary)
	}
}

func TestTruncateAndFitTextAreRuneAndUTF16Safe(t *testing.T) {
	if got := spa.Truncate("абвгде", 4); got != "абв…" {
		t.Errorf("%q", got)
	}
	if got := spa.Truncate("  коротко  ", 20); got != "коротко" {
		t.Errorf("%q", got)
	}
	s := strings.Repeat("😀", 700) // 1400 UTF-16 единиц
	got := spa.FitText(s, 1024)
	if spa.UTF16Len(got) > 1024 || !utf8.ValidString(got) || !strings.HasSuffix(got, "…") {
		t.Errorf("fitText: %d единиц, valid=%v", spa.UTF16Len(got), utf8.ValidString(got))
	}
	if spa.FitText("коротко", 1024) != "коротко" {
		t.Error("короткий текст не меняется")
	}
}

func TestEveryTextKeyUsedByTheViewsExists(t *testing.T) {
	// Прогон по всем экранам: ни один ключ не остаётся «сырым» (checkScreen проверяет и тексты, и кнопки).
	e := entryFix(7, apiclient.Watching, 5, p(int32(12)))
	e.Rating = p(int32(5))
	e.Note = p("n")
	card := cardFromEntry(e)
	for name, v := range map[string]View{
		"menu":       menuView("ru", &apiclient.Summary{Total: 1, Limit: p(int64(3))}),
		"search":     searchPromptView("ru"),
		"card":       cardView("ru", card, "m", cardOpts{}),
		"done":       cardView("ru", card, "m", cardOpts{JustCompleted: true}),
		"status":     statusView("ru", card, "m"),
		"rating":     ratingView("ru", card, "m"),
		"del":        confirmView("ru", "diary.confirm_delete", card, "diary.btn_yes_delete", actDelYes, "m"),
		"planned":    confirmView("ru", "diary.confirm_planned", card, "diary.btn_yes_reset", actStatusYes, "m"),
		"note":       notePromptView("ru", card, "m"),
		"help":       helpView("ru"),
		"empty list": listView("ru", "", "r", 1, &apiclient.EntryPage{}, nil),
	} {
		checkScreen(t, name, v, maxText)
	}
}

func statsFix() *apiclient.Stats {
	return &apiclient.Stats{
		Period: apiclient.All, Total: 6, Episodes: 25, Minutes: 520, MinutesIsEstimate: true, AvgRating: p(7.0),
		ByStatus:           apiclient.StatusCounts{Planned: 1, Watching: 1, Completed: 2, OnHold: 1, Dropped: 1},
		RatingDistribution: []int64{0, 0, 1, 0, 0, 0, 1, 0, 2, 0},
		TopGenres:          []apiclient.GenreCount{{Name: "Драма", Count: 2}, {Name: "Комедия", Count: 2}, {Name: "Экшен", Count: 2}},
	}
}

func TestStatsScreenShowsEveryFigureAndMarksTimeAsAnEstimate(t *testing.T) {
	v := statsView("ru", statsFix(), "o")
	checkScreen(t, "stats", v, maxText)
	for _, want := range []string{
		"за всё время", "Тайтлов: 6", "смотрю 1", "просмотрено 2", "Просмотрено серий: 25",
		"≈ 8 ч 40 мин (оценка)", "Средняя оценка: 7.0", " 9 ▰▰▰▰▰▰▰▰▰▰ 2", " 3 ▰▰▰▰▰ 1", "Драма (2), Комедия (2), Экшен (2)",
	} {
		if !strings.Contains(v.Text, want) {
			t.Errorf("нет %q:\n%s", want, v.Text)
		}
	}
	if !hasData(v, "sv:y:o") || !hasData(v, "sv:a:o") || !hasData(v, "sv:m:o") {
		t.Error("переключатель периода: всё время, год, месяц")
	}
	green := func(v View) []string {
		var out []string
		for _, r := range v.Inline {
			for _, b := range r {
				if b.Style == styleSuccess {
					out = append(out, b.Text)
				}
			}
		}
		return out
	}
	if g := strings.Join(green(v), "|"); g != "За всё время|Обзор" {
		t.Errorf("активные период и раздел зелёные: %q", g)
	}
	year := statsFix()
	year.Period = apiclient.Year
	yv := statsView("ru", year, "o")
	if !strings.Contains(yv.Text, "за год") || strings.Join(green(yv), "|") != "За год|Обзор" {
		t.Errorf("год: %s %v", yv.Text, green(yv))
	}
}

func TestStatsOfAnEmptyDiaryExplainsAndHasNoNumbers(t *testing.T) {
	v := statsView("ru", &apiclient.Stats{Period: apiclient.All, RatingDistribution: make([]int64, 10)}, "o")
	if !strings.Contains(v.Text, "нечего считать") || strings.Contains(v.Text, "Средняя") {
		t.Errorf("%s", v.Text)
	}
	// без оценок нет ни средней, ни распределения
	st := statsFix()
	st.AvgRating, st.RatingDistribution = nil, make([]int64, 10)
	if v := statsView("ru", st, "o"); strings.Contains(v.Text, "Средняя оценка") || strings.Contains(v.Text, "Оценки:") {
		t.Errorf("%s", v.Text)
	}
}

func TestHumanTime(t *testing.T) {
	cases := map[int64]string{0: "0 мин", 59: "59 мин", 60: "1 ч 0 мин", 520: "8 ч 40 мин", 1440: "1 д 0 ч", 4500: "3 д 3 ч"}
	for m, want := range cases {
		if got := humanTime("ru", m); got != want {
			t.Errorf("humanTime(%d) = %q, want %q", m, got, want)
		}
	}
}

func TestSettingsButtonsCarryTheTargetValueNotAToggle(t *testing.T) {
	v := settingsView("ru", &apiclient.DiarySettings{ListPublic: false, NotifyNewEpisodes: true}, "https://t.me/anime_hub_bot?start=from_diary", nil)
	checkScreen(t, "settings", v, maxText)
	if !hasData(v, "sf:p:1") || !hasData(v, "sf:n:0") {
		t.Errorf("кнопки несут целевое значение: %v", allButtons(v))
	}
	var link string
	for _, b := range allButtons(v) {
		link += b.URL
	}
	if link != "https://t.me/anime_hub_bot?start=from_diary" {
		t.Errorf("ссылка на общие настройки в хабе: %q", link)
	}
	if !strings.Contains(v.Text, "Публичный список: :toggle_off:") || !strings.Contains(v.Text, "новых сериях: :toggle_on:") || strings.Contains(v.Text, "пока только сохраняются") {
		t.Errorf("%s", v.Text)
	}
	// хаб ещё не зарегистрирован: экран без ссылки, но рабочий
	if v := settingsView("ru", &apiclient.DiarySettings{}, "", nil); len(allButtons(v)) != 4 {
		t.Errorf("без ссылки: %v", allButtons(v))
	}
}

// ---------- импорт ----------

func TestImportSourceScreenOffersShikimoriKitsuAndTheInstructionForOtherSites(t *testing.T) {
	v := importSourceView("ru")
	checkScreen(t, "import-source", v, maxText)
	if !hasData(v, "ims") || !hasData(v, "imk") || !hasData(v, "imf") || !hasData(v, "imy") || !hasData(v, "imh") || !strings.Contains(texts(v), "Kitsu") {
		t.Errorf("%v", allButtons(v))
	}
	for _, src := range importSources {
		ask := importAskView("ru", src)
		checkScreen(t, "import-ask-"+src, ask, maxText)
		if !strings.Contains(ask.Text, importSourceName(src)) {
			t.Errorf("%s: в просьбе ввести ник нет названия сайта: %q", src, ask.Text)
		}
	}
	help := importHelpView("ru")
	checkScreen(t, "import-help", help, maxText)
	for _, want := range []string{"AnimeOn", "anixart-to-shikimori"} {
		if !strings.Contains(help.Text, want) || !hasData(help, "ims") {
			t.Errorf("инструкция без %q или без кнопки Shikimori: %q", want, help.Text)
		}
	}
}

func TestImportProgressShowsLiveCountersAndARefreshButton(t *testing.T) {
	j := importJob("running", 340, 120)
	j.Added, j.Skipped, j.SkippedAdult, j.NotFound = 100, 10, 7, 3
	v := importView("ru", j, nil)
	checkScreen(t, "import-progress", v, maxText)
	for _, want := range []string{"Импорт из Shikimori · morr", "▰▰▰▰▱▱▱▱▱▱ 120 / 340", "Добавлено: 100 · уже были: 10 · 18+: 7 · не найдено: 3"} {
		if !strings.Contains(v.Text, want) {
			t.Errorf("нет %q:\n%s", want, v.Text)
		}
	}
	if !hasData(v, "imr:6e068cea-75fe-45e6-839d-ad5a05c20925") {
		t.Error("кнопка «Обновить» несёт id задачи")
	}
	loading := importView("ru", importJob("queued", 0, 0), nil)
	if !strings.Contains(loading.Text, "Загружаю список") || strings.Contains(loading.Text, "/ 0") {
		t.Errorf("пока список не загружен: %q", loading.Text)
	}
}

func TestImportFinalReportIsHonestAboutTheLimitAndOffersPro(t *testing.T) {
	j := importJob("done", 340, 340)
	j.Added, j.Skipped, j.SkippedAdult, j.NotFound, j.OverLimit = 280, 10, 7, 3, 40
	pro := [][]Button{row(Button{Text: "Купить Pro", URL: "https://t.me/hub?start=plan_pro"})}
	v := importView("ru", j, pro)
	checkScreen(t, "import-done", v, maxText)
	for _, want := range []string{"Импорт завершён", "Добавлено: 280", "18+: 7", "Не поместилось в лимит тарифа: 40", "С Pro лимита нет"} {
		if !strings.Contains(v.Text, want) {
			t.Errorf("нет %q:\n%s", want, v.Text)
		}
	}
	var link string
	for _, b := range allButtons(v) {
		link += b.URL
	}
	if link != "https://t.me/hub?start=plan_pro" {
		t.Errorf("кнопка Pro: %q", link)
	}
	if !hasData(v, "ls:a:r:1") {
		t.Error("после импорта можно открыть списки")
	}
	for _, b := range allButtons(v) {
		if strings.HasPrefix(b.Data, "imr:") {
			t.Error("у завершённого импорта нет кнопки «Обновить»")
		}
	}
	// без лимита блока про Pro нет
	ok := importJob("done", 5, 5)
	if v := importView("ru", ok, nil); strings.Contains(v.Text, "лимит") {
		t.Errorf("%q", v.Text)
	}
}

func TestImportFailureMessagesAreSpecificAndFriendly(t *testing.T) {
	want := map[string]string{
		"profile_not_found":     "Профиль «morr» на Shikimori не найден",
		"profile_private":       "Профиль или список закрыт",
		"empty_list":            "Список пуст или закрыт",
		"shikimori_unavailable": "Shikimori сейчас недоступен",
		"kitsu_unavailable":     "Shikimori сейчас недоступен", // источник берётся из задачи (в тесте shikimori)
		"something_new":         "Не удалось выполнить импорт",
	}
	for code, text := range want {
		j := importJob("failed", 0, 0)
		j.Error = p(code)
		v := importView("ru", j, nil)
		checkScreen(t, code, v, maxText)
		if !strings.Contains(v.Text, text) {
			t.Errorf("%s: %q", code, v.Text)
		}
		if !hasData(v, "ims") {
			t.Errorf("%s: нужна кнопка «Повторить импорт»", code)
		}
	}
}

// unescapedReserved возвращает первый зарезервированный символ MarkdownV2 вне блоков кода, который не экранирован.
func unescapedReserved(md string) string {
	const reserved = "_*[]()~`>#+-=|{}.!"
	inCode := false
	rs := []rune(md)
	for i := 0; i < len(rs); i++ {
		if inCode {
			switch {
			case rs[i] == '\\':
				i++ // в блоке кода экранируются только ` и \
			case rs[i] == '`' && string(rs[i:min(i+3, len(rs))]) == "```":
				inCode, i = false, i+2
			}
			continue
		}
		switch {
		case rs[i] == '\\':
			i++
		case rs[i] == '`' && string(rs[i:min(i+3, len(rs))]) == "```":
			inCode, i = true, i+2
		case strings.ContainsRune(reserved, rs[i]):
			return string(rs[i])
		}
	}
	return ""
}

func TestCardTextSurvivesMarkdownV2WithHostileTitles(t *testing.T) {
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e.Title.Name = "Re:Zero -Starting Life_in [Another] World- (2nd Season)! #1 ~`tilde`~ a\\b"
	e.Title.NameOrig = "Re:ゼロから始める異世界生活 2nd Season | v1.0 > x"
	e.Note = p("заметка: 1+1=2, [ссылка](http://x) * _ ~ ` > # + - = | { } . !")
	for name, v := range map[string]View{
		"card":   cardView("ru", cardFromEntry(e), "m", cardOpts{}),
		"done":   cardView("ru", cardFromEntry(e), "m", cardOpts{JustCompleted: true}),
		"rating": ratingView("ru", cardFromEntry(e), "m"),
		"status": statusView("ru", cardFromEntry(e), "m"),
	} {
		checkScreen(t, name, v, maxCaption)
		if !strings.Contains(v.Plain, "Re:Zero") {
			t.Errorf("%s: %s", name, v.Plain)
		}
	}
}

func TestCardTableKeepsEveryLineTheSameWidthAndWrapsLongNames(t *testing.T) {
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e.Title.Name = strings.Repeat("Очень длинное название тайтла ", 12)
	e.Title.NameOrig = "進撃の巨人 The Final Season Part 2 Extended Edition Director's Cut"
	table := cardTable("ru", cardFromEntry(e))
	lines := strings.Split(table, "\n")
	for i, l := range lines {
		if spa.DisplayWidth(l) != 36 {
			t.Errorf("строка %d шириной %d: %q", i, spa.DisplayWidth(l), l)
		}
	}
	if n := len(lines); n > 16 {
		t.Errorf("таблица раздулась до %d строк", n)
	}
	if !strings.Contains(table, "…") {
		t.Error("слишком длинное название обрезается многоточием")
	}
}

func TestSearchWaitScreenHasNoButtonsAndNamesTheQuery(t *testing.T) {
	v := searchWaitView("ru", "атака титанов")
	checkScreen(t, "wait", v, maxText)
	if !strings.Contains(v.Text, "Ищу «атака титанов»") || len(v.Rows) != 0 {
		t.Errorf("%+v", v)
	}
}

// Экран настроек — таблица «параметр — состояние» и кнопки-выключатели по две в ряд.
func TestSettingsAreATableWithPairedToggleButtons(t *testing.T) {
	st := &apiclient.DiarySettings{ListPublic: true, GroupFranchises: true}
	v := settingsView("ru", st, "https://t.me/hub", []apiclient.SourceInfo{{Code: "shikimori", Name: "Shikimori"}, {Code: "anilibria", Name: "AniLiberty"}})
	if !strings.Contains(v.Rich, "<table") || !strings.Contains(v.Rich, "Публичный список") || !strings.Contains(v.Rich, "Источник названий и постеров") {
		t.Errorf("настройки — таблица: %s", v.Rich)
	}
	if len(v.Rows) < 3 || len(v.Rows[0]) != 2 || len(v.Rows[1]) != 2 {
		t.Fatalf("выключатели по два в ряд: %+v", v.Rows)
	}
	pub := v.Rows[0][0]
	if pub.Style != styleSuccess || pub.Data != "sf:p:0" || !strings.HasPrefix(pub.Text, ":toggle_on:") {
		t.Errorf("включённый — зелёный, тап выключает: %+v", pub)
	}
	notify := v.Rows[0][1]
	if notify.Style != "" || notify.Data != "sf:n:1" || !strings.HasPrefix(notify.Text, ":toggle_off:") {
		t.Errorf("выключенный — без цвета, тап включает: %+v", notify)
	}
}
