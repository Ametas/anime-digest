package main

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// listItem — строка списка дневника: запись или франшиза (группа из нескольких записей одной франшизы).
type listItem struct {
	Entry *apiclient.Entry
	Group *apiclient.DiaryFranchise
}

// listView — список записей одного статуса (status == "" — все): вкладки, 8 записей, сортировка, страницы.
func listView(lang, status, sort string, pageNo int, p *apiclient.EntryPage, s *apiclient.Summary, ex ...listExtra) View {
	items := make([]listItem, 0, len(p.Items))
	for i := range p.Items {
		items = append(items, listItem{Entry: &p.Items[i]})
	}
	return renderList(lang, status, sort, pageNo, items, p.NextCursor != nil, s, first(ex))
}

// groupedListView — тот же список, сгруппированный по франшизам: франшиза с двумя и более записями — одна строка.
func groupedListView(lang, status, sort string, pageNo int, p *apiclient.GroupedPage, s *apiclient.Summary, ex ...listExtra) View {
	// вкладки считают строки списка (франшиза — одна строка), а не записи
	if s != nil {
		g := *s
		g.Counts, g.Total = s.Grouped, s.GroupedTotal
		s = &g
	}
	items := make([]listItem, 0, len(p.Items))
	for _, it := range p.Items {
		items = append(items, listItem{Entry: it.Entry, Group: it.Franchise})
	}
	return renderList(lang, status, sort, pageNo, items, p.NextCursor != nil, s, first(ex))
}

// listExtra — то, что бот узнаёт у API для фильтров списка: выбранный жанр (0 — все) и жанровые фасеты со счётчиками.
type listExtra struct {
	Genre  int64
	Rating int64 // фильтр по своей оценке (0 — любые)
	Facets *apiclient.DiaryFacets
	// Media — раздел списка; Sections — показать переключатель «Аниме / Манга» (манга включена).
	Media    apiclient.MediaType
	Sections bool
	// Friend — это дневник друга (связь `Link`), а не мой: тот же экран (вкладки, таблица, страницы), но без жанров и сортировки, а вкладки
	// и страницы ведут в дневник друга.
	Friend *friendList
}

// friendList — чей дневник показывает общий экран списка.
type friendList struct {
	Link int64
	Name string
}

func first(ex []listExtra) listExtra {
	if len(ex) == 0 {
		return listExtra{}
	}
	return ex[0]
}

func renderList(lang, status, sort string, pageNo int, items []listItem, hasNext bool, s *apiclient.Summary, ex listExtra) View {
	title := i18n.T(lang, "diary.btn_all")
	if status != "" {
		title = statusIn(lang, ex.Media, apiclient.Status(status))
	}
	count := int64(len(items))
	if s != nil {
		count = s.Total
		if status != "" {
			count = countFor(s, apiclient.Status(status))
		}
	}
	// Фильтр по жанру сужает счёт: у жанра в фасетах свой счётчик (с учётом статуса)
	genreName := ""
	if ex.Genre > 0 && ex.Facets != nil {
		for _, g := range ex.Facets.Genres {
			if g.Id == ex.Genre {
				genreName, count = g.Name, g.Count
			}
		}
	}
	// Текстовой шапки у экрана нет: всё нужное — вкладки, фильтры и таблица. Короткий текст остаётся только запасным вариантом для клиентов без Rich.
	text := i18n.T(lang, "diary.list_title", "status", title, "count", count)
	if genreName != "" {
		text += " · " + i18n.T(lang, "diary.list_genre", "genre", genreName)
	}
	v := View{}
	empty := len(items) == 0
	if empty {
		text += "\n\n" + i18n.T(lang, "diary.list_empty")
	}
	v.Text = spa.FitText(text, maxText)
	code := inSection(ex.Media, statusCode(status))
	back := backTab(code, sort, pageNo)
	pageData := func(n int) string { return cbData(actList, code, sort, strconv.Itoa(n)) }
	if ex.Friend != nil {
		back = "m" // карточка открывается из чужого списка: после действия она вернёт в меню, а «Назад» ведёт стек навигации
		link := strconv.FormatInt(ex.Friend.Link, 10)
		pageData = func(n int) string { return cbData(actFriendDiary, link, code, strconv.Itoa(n)) }
		text = i18n.T(lang, "diary.friend_list_title", "name", spa.Truncate(ex.Friend.Name, 40), "status", title, "count", count)
		v.Text = spa.FitText(text, maxText)
	}
	// Записи — таблица без шапки из двух колонок (название кнопкой, тип или «франшиза»); без Rich те же записи — обычные кнопки.
	var rows [][]spa.RichCell
	var classic [][]Button
	var names []Button
	for _, it := range items {
		switch {
		case it.Group != nil:
			g := it.Group
			b := btn(spa.TruncateMiddle(g.Name, nameMaxColumn), actFranchiseView, strconv.FormatInt(g.Id, 10), back)
			b.Style = stylePrimary // франшиза — одна строка из нескольких записей: выделена цветом
			names = append(names, b)
			rows = append(rows, []spa.RichCell{buttonCell(b), textCell(i18n.T(lang, "diary.group_kind", "count", g.EntriesCount))})
			c := b
			c.Text = i18n.T(lang, "diary.group_row", "name", spa.TruncateMiddle(g.Name, 30), "count", g.EntriesCount)
			classic = append(classic, row(c))
		case it.Entry != nil:
			e := it.Entry
			b := btn(spa.TruncateMiddle(e.Title.Name, nameMaxColumn), actTitle, strconv.FormatInt(e.Title.Id, 10), back)
			names = append(names, b)
			rows = append(rows, []spa.RichCell{buttonCell(b), textCell(kindShort(lang, e.Title.Kind))})
			c := b
			c.Text = fmt.Sprintf("%s · %s", spa.TruncateMiddle(e.Title.Name, 36), shortProgress(*e))
			classic = append(classic, row(c))
		}
	}
	distinctLabels(names) // одинаковые названия различаются номером; в таблице и в клавиатуре без Rich
	for i := range rows {
		rows[i][0] = buttonCell(names[i])
	}
	var cls []Button
	for i := range classic {
		cls = append(cls, classic[i][0])
	}
	distinctLabels(cls)
	for i := range classic {
		classic[i] = row(cls[i])
	}
	// Фильтры внутри сообщения: жанры с числом тайтлов, разделитель, сортировка; затем таблица и страницы под ней.
	var genreRows [][]Button
	var sortRow, mediaSwitch []Button
	var rich strings.Builder
	if ex.Friend != nil {
		rich.WriteString(spa.RichBoldParagraph(i18n.T(lang, "diary.friend_list_head", "name", spa.Truncate(ex.Friend.Name, 40))))
	}
	if ex.Sections {
		mediaSwitch = mediaRow(lang, sectionOr(ex.Media), func(m apiclient.MediaType) string {
			if ex.Friend != nil {
				return cbData(actFriendDiary, strconv.FormatInt(ex.Friend.Link, 10), inSection(m, "a"), "1")
			}
			return listMemAction(m)
		})
		rich.WriteString(spa.RichButtons("center", mediaSwitch...))
	}
	if ex.Friend == nil {
		genreRows, sortRow = listFilters(lang, code, sort, ex)
		for _, r := range genreRows {
			rich.WriteString(spa.RichButtons("center", r...))
		}
		if len(genreRows) > 0 {
			rich.WriteString(spa.RichDivider)
		}
		rich.WriteString(spa.RichButtons("center", sortRow...))
	}
	if empty {
		rich.WriteString(spa.RichParagraph(i18n.T(lang, "diary.list_empty")))
	} else {
		rich.WriteString(spa.RichTable(rows...))
	}
	pager := pager3(lang, pageNo, hasNext, pageData)
	if !empty || pageNo > 1 {
		rich.WriteString(spa.RichButtons("center", pager...))
	}
	v.Rich = rich.String()
	if mediaSwitch != nil {
		v.Inline = append(v.Inline, mediaSwitch)
	}
	v.Inline = append(v.Inline, genreRows...)
	if sortRow != nil {
		v.Inline = append(v.Inline, sortRow)
	}
	v.ClassicOnly = classic
	if !empty || pageNo > 1 {
		v.ClassicOnly = append(v.ClassicOnly, pager)
	}
	// Под сообщением остаются вкладки статусов и «Меню».
	v.Rows = append(v.Rows, tabsRow(lang, code, sort, ex.Friend)...)
	return v
}

// listFilters — кнопки фильтров списка: ряды жанров по три («Все жанры (N)» первой, активный зелёный, в подписи число тайтлов) и ряд сортировки.
func listFilters(lang, code, sort string, ex listExtra) ([][]Button, []Button) {
	var genreRows [][]Button
	if ex.Facets != nil && len(ex.Facets.Genres) > 0 {
		all := btn(i18n.T(lang, "diary.genre_all", "count", ex.Facets.Total), actListGenre, "0", inSection(ex.Media, "a"))
		if ex.Genre == 0 {
			all.Style = styleSuccess
		}
		chips := []Button{all}
		for _, g := range ex.Facets.Genres {
			b := btn(fmt.Sprintf("%s (%d)", spa.Truncate(g.Name, 14), g.Count), actListGenre, strconv.FormatInt(g.Id, 10), inSection(ex.Media, "a"))
			if g.Id == ex.Genre {
				b.Style = styleSuccess
			}
			chips = append(chips, b)
		}
		for i := 0; i < len(chips); i += 3 {
			genreRows = append(genreRows, chips[i:min(i+3, len(chips))])
		}
	}
	byRecent := btn(i18n.T(lang, "diary.sort_recent"), actList, code, "r", "1")
	byName := btn(i18n.T(lang, "diary.sort_name"), actList, code, "n", "1")
	if sort == "n" {
		byName.Style = styleSuccess
	} else {
		byRecent.Style = styleSuccess
	}
	sortRow := []Button{byRecent, byName}
	if ex.Rating > 0 {
		// фильтр по оценке пришёл из статистики: его видно и можно снять одним нажатием
		chip := btn(i18n.T(lang, "diary.list_rating_chip", "rating", ex.Rating), actListRating, "0", inSection(ex.Media, "a"))
		chip.Style = styleSuccess
		sortRow = append(sortRow, chip)
	}
	return genreRows, sortRow
}

// franchiseDiaryView — экран франшизы: таблица всех тайтлов франшизы в порядке выхода (кнопка с названием и годом, рядом статус и прогресс записи
// или прочерк), сколько из них в дневнике и кнопка «Добавить весь состав». origin — откуда пришли (токен `m`, `l.<статус>.<сорт>.<стр>` или `c.<тайтл>`);
// карточки тайтлов вернут сюда.
func franchiseDiaryView(lang string, f *apiclient.FranchiseView, origin, cardBack string, mainOnly bool) View {
	head := spa.Truncate(f.Name, 60)
	t := [][]spa.RichCell{
		{{Text: head, Colspan: 3, Bold: true}},
		{
			{Text: i18n.T(lang, "diary.col_name"), Header: true},
			{Text: i18n.T(lang, "diary.col_year"), Header: true},
			{Text: i18n.T(lang, "diary.col_status"), Header: true},
		},
	}
	var classic [][]Button
	mine := 0
	seen := map[string]int{}
	for _, ti := range f.Titles {
		state := "—"
		if ti.Status != nil {
			mine++
			total := "?"
			if ti.EpisodesTotal != nil && *ti.EpisodesTotal > 0 {
				total = strconv.Itoa(int(*ti.EpisodesTotal))
			}
			prog := int32(0)
			if ti.Progress != nil {
				prog = *ti.Progress
			}
			state = fmt.Sprintf("%s · %d/%s", statusLabel(lang, *ti.Status), prog, total)
		}
		name := spa.TruncateMiddle(ti.Name, nameMaxFranchise)
		key := name + "|" + yearText(ti.Year)
		seen[key]++
		if n := seen[key]; n > 1 {
			name += " (" + strconv.Itoa(n) + ")"
		}
		b := btn(name, actTitle, strconv.FormatInt(ti.Id, 10), cardBack)
		if ti.Status != nil {
			b.Style = styleSuccess // уже в дневнике: цвет кнопки, а не значок
		}
		t = append(t, []spa.RichCell{buttonCell(b), textCell(yearText(ti.Year)), textCell(state)})
		cb := b
		cb.Text = fmt.Sprintf("%s · %s · %s", spa.TruncateMiddle(name, 32), yearText(ti.Year), state)
		classic = append(classic, row(cb))
	}
	summary := i18n.T(lang, "diary.franchise_summary", "mine", mine, "total", f.TitlesTotal)
	switch {
	case f.MainOnly && f.Hidden > 0:
		summary += " " + i18n.T(lang, "diary.franchise_hidden", "hidden", f.Hidden)
	}
	if f.MainOnly && f.Approximate {
		// у части тайтлов признака от источника ещё нет (он не отвечал): они отнесены по виду, и это нужно сказать
		summary += " " + i18n.T(lang, "diary.franchise_main_approx")
	}
	v := View{Text: spa.FitText(head+"\n\n"+summary, maxText)}
	v.Rich = spa.RichTable(t...) + spa.RichParagraph(summary)
	v.ClassicOnly = classic
	// «Добавить всю франшизу» нужна, только пока в показанном (с учётом фильтра) есть то, чего нет в дневнике.
	if mine < len(f.Titles) {
		addAll := btn(i18n.T(lang, "diary.btn_add_all"), actFranchiseAdd, strconv.FormatInt(f.Id, 10), origin)
		addAll.Style = stylePrimary
		v.Rows = append(v.Rows, row(addAll))
	}
	v.Rows = append(v.Rows,
		row(mainOnlyButton(lang, mainOnly, actMainOnlyDiary, strconv.FormatInt(f.Id, 10), origin)),
	)
	return v
}

// addAllSummary — итог «добавить весь состав» для всплывающей подсказки.
func addAllSummary(lang string, r *apiclient.AddAllResult) string {
	parts := []string{i18n.T(lang, "diary.add_all_done", "added", r.Added, "existing", r.Existing)}
	if r.Skipped > 0 {
		parts = append(parts, i18n.T(lang, "diary.add_all_skipped", "skipped", r.Skipped))
	}
	if r.LimitReached {
		parts = append(parts, i18n.T(lang, "diary.add_all_limit"))
	}
	return strings.Join(parts, " ")
}

func shortProgress(e apiclient.Entry) string {
	total := "?"
	if n := unitsTotal(e.Title.Manga, e.Title.EpisodesTotal); n != nil && *n > 0 {
		total = strconv.Itoa(int(*n))
	}
	return fmt.Sprintf("%d/%s", e.Progress, total)
}

func countFor(s *apiclient.Summary, st apiclient.Status) int64 {
	switch st {
	case apiclient.Planned:
		return s.Counts.Planned
	case apiclient.Watching:
		return s.Counts.Watching
	case apiclient.Completed:
		return s.Counts.Completed
	case apiclient.OnHold:
		return s.Counts.OnHold
	case apiclient.Dropped:
		return s.Counts.Dropped
	}
	return 0
}

// tabsRow — вкладки статусов; активная зелёная.
func tabsRow(lang, activeCode, sort string, friend *friendList) [][]Button {
	media, _ := sectionOf(activeCode)
	codes := []string{"a", "w", "p", "c", "h", "d"}
	label := func(code string) string {
		name := i18n.T(lang, "diary.btn_all")
		if code != "a" {
			name = statusIn(lang, media, apiclient.Status(statusCodes[code]))
		}
		return name
	}
	var rows [][]Button
	for i := 0; i < len(codes); i += 3 {
		var r []Button
		for _, code := range codes[i : i+3] {
			tab := inSection(media, code)
			b := btn(label(code), actList, tab, sort, "1")
			if friend != nil {
				b = btn(label(code), actFriendDiary, strconv.FormatInt(friend.Link, 10), tab, "1")
			}
			if tab == activeCode {
				b.Style = styleSuccess
			}
			r = append(r, b)
		}
		rows = append(rows, r)
	}
	return rows
}
