package main

import (
	"fmt"
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// menuView — главное меню; read — счётчики манги (nil — раздел выключен).
func menuView(lang string, s, read *apiclient.Summary) View {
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
		if read != nil {
			rows = append(rows, row(btn(i18n.T(lang, "diary.btn_my_manga", "total", read.Total), actMangaMem)))
		}
	}
	rows = append(rows,
		row(btn(i18n.T(lang, "diary.btn_search"), actSearchAsk), btn(i18n.T(lang, "diary.btn_stats"), actStats, "a")),
		row(btn(i18n.T(lang, "diary.btn_import"), actImport), btn(i18n.T(lang, "diary.btn_settings"), actSettings)),
		row(btn(i18n.T(lang, "diary.btn_notify_all"), actNotifyAll), btn(i18n.T(lang, "diary.btn_friends"), actFriends)),
	)
	return View{Text: text, Rows: rows}
}

func searchPromptView(lang string) View {
	return View{Text: i18n.T(lang, "diary.search_prompt")}
}

func pagerRow(lang string, page int, hasNext bool, data func(int) string) []Button {
	var nav []Button
	if page > 1 {
		nav = append(nav, Button{Text: pagePrevArrow, Data: data(page - 1)})
	}
	if page > 1 || hasNext {
		nav = append(nav, Button{Text: i18n.T(lang, "diary.page_of", "page", page), Data: data(page)})
	}
	if hasNext {
		nav = append(nav, Button{Text: pageNextArrow, Data: data(page + 1)})
	}
	return nav
}
