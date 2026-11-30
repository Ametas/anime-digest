package main

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

func menuView(lang string, s *apiclient.Summary) View {
	text := i18n.T(lang, "diary.menu_title")
	var rows [][]Button
	if s != nil {
		limit := ""
		if s.Limit != nil {
			limit = i18n.T(lang, "diary.menu_limit", "used", s.Used, "limit", *s.Limit)
		}
		text += "\n\n" + i18n.T(lang, "diary.menu_counts", "total", s.Total, "limit", limit)
		if s.Total == 0 {
			text += "\n\n" + i18n.T(lang, "diary.menu_empty")
		} else {
			// счётчики по статусам — в тексте, а список открывается одной кнопкой: вкладки (в том числе «Все») и фильтры — уже на экране списка
			counts := map[apiclient.Status]int64{
				apiclient.Watching: s.Counts.Watching, apiclient.Planned: s.Counts.Planned, apiclient.Completed: s.Counts.Completed,
				apiclient.OnHold: s.Counts.OnHold, apiclient.Dropped: s.Counts.Dropped,
			}
			var parts []string
			for _, st := range statusOrder {
				parts = append(parts, fmt.Sprintf("%s %d", statusLabel(lang, st), counts[st]))
			}
			text += "\n" + strings.Join(parts, " · ")
		}
		open := btn(i18n.T(lang, "diary.btn_my_list", "total", s.Total), actListMem)
		open.Style = stylePrimary
		rows = append(rows, row(open))
	}
	rows = append(rows,
		row(btn(i18n.T(lang, "diary.btn_search"), actSearchAsk), btn(i18n.T(lang, "diary.btn_stats"), actStats, "a")),
		row(btn(i18n.T(lang, "diary.btn_import"), actImport), btn(i18n.T(lang, "diary.btn_settings"), actSettings)),
		row(btn(i18n.T(lang, "diary.btn_friends"), actFriends)),
	)
	return View{Text: text, Rows: rows}
}

func searchPromptView(lang string) View {
	return View{Text: i18n.T(lang, "diary.search_prompt"), Rows: [][]Button{toMenu(lang)}}
}

func searchLine(lang string, it apiclient.SearchItem) string {
	var extra []string
	if k := kindLabel(lang, it.Kind); k != "" {
		extra = append(extra, k)
	}
	if it.Year != nil {
		extra = append(extra, strconv.Itoa(int(*it.Year)))
	}
	return fitLine(it.Name, extra...)
}

// minSearchRunes — короче запрос API отклоняет («нужно хотя бы 2 символа»), экран ожидания для него не нужен.
const minSearchRunes = 2

// searchWaitView — страница ожидания поиска по локальному каталогу (источников нет, переключать нечего). Для поиска по источникам
// ожидание рисует searchScreenView с Waiting: таблица с «Ищу…», кнопки источников и режима остаются на месте.
func searchWaitView(lang, query string) View {
	return View{Text: i18n.T(lang, "diary.search_wait", "q", spa.Truncate(query, 60))}
}

func searchResultsView(lang, query string, p *apiclient.SearchPage, pageNo int) View {
	if len(p.Items) == 0 {
		return View{Text: spa.FitText(i18n.T(lang, "diary.search_empty", "q", spa.Truncate(query, 60)), maxText),
			Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_search"), actSearchAsk)), toMenu(lang)}}
	}
	head := spa.Truncate(query, 60)
	back := backSearch(pageNo)
	var rows []titleRow
	for _, it := range p.Items {
		classic := btn(searchLine(lang, it), actTitle, strconv.FormatInt(it.Id, 10), back)
		if it.InDiary != nil {
			classic.Style = styleSuccess // уже в дневнике: цвет кнопки, а не значок
		}
		name := classic
		name.Text = spa.TruncateMiddle(it.Name, nameMaxColumn)
		rows = append(rows, titleRow{Name: name, Kind: kindShort(lang, it.Kind), Year: yearText(it.Year), Classic: classic})
	}
	distinctRows(rows)
	pager := pager3(lang, pageNo, p.HasMore, func(n int) string { return cbData(actSearchPg, strconv.Itoa(n)) })
	v := View{Text: head, Rich: titlesTable(lang, head, rows) + spa.RichButtons("center", pager...)}
	v.ClassicOnly = append(classicRows(rows), pager)
	v.Rows = [][]Button{row(btn(i18n.T(lang, "diary.btn_search"), actSearchAsk), btn(i18n.T(lang, "diary.btn_menu"), actMenu))}
	return v
}

func pagerRow(lang string, page int, hasNext bool, data func(int) string) []Button {
	var nav []Button
	if page > 1 {
		nav = append(nav, Button{Text: "◀", Data: data(page - 1)})
	}
	if page > 1 || hasNext {
		nav = append(nav, Button{Text: i18n.T(lang, "diary.page_of", "page", page), Data: data(page)})
	}
	if hasNext {
		nav = append(nav, Button{Text: "▶", Data: data(page + 1)})
	}
	return nav
}
