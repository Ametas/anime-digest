package main

import (
	"strconv"
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// franchiseScreen — состав франшизы: страница участников и откуда пришли (страница поиска, на которую вернёт «Назад»).
type franchiseScreen struct {
	Lang       string
	Source     string
	SourceName string
	ExternalID string
	Page       int // страница состава
	SearchPage int // страница поиска, с которой открыли
	Result     *apiclient.FranchisePage
	// Grid — открыта развёртка номеров страниц (вместо участников и стрелок), Block — её блок с нуля.
	Grid  bool
	Block int
}

// backFranchise — токен «назад» из карточки участника в состав франшизы: `f.<источник>.<id>.<страница состава>.<страница поиска>`.
func backFranchise(source, ext string, page, searchPage int) string {
	return strings.Join([]string{"f", source, ext, strconv.Itoa(page), strconv.Itoa(searchPage)}, ".")
}

func franchiseView(fs franchiseScreen) View {
	res := fs.Result
	head := fs.SourceName
	if res != nil && res.Name != nil && *res.Name != "" {
		head = spa.Truncate(*res.Name, 60)
	}
	var cells []spa.RichCell
	var classic [][]Button
	var table string
	var message string
	var pager []Button
	var grid [][]Button // развёртка номеров страниц
	back := backFranchise(fs.Source, fs.ExternalID, fs.Page, fs.SearchPage)
	switch {
	case res == nil || res.Status == apiclient.SearchStatusEmpty:
		message = i18n.T(fs.Lang, "diary.franchise_empty")
	case res.Status == apiclient.SearchStatusUnavailable:
		message = i18n.T(fs.Lang, "diary.source_unavailable", "source", fs.SourceName)
	case res.Status == apiclient.SearchStatusRateLimited:
		secs := int64(10)
		if res.RetryAfterSecs != nil {
			secs = *res.RetryAfterSecs
		}
		message = i18n.T(fs.Lang, "diary.source_rate_limited", "source", fs.SourceName, "secs", secs)
	default:
		var rows []titleRow
		for _, h := range res.Items {
			rows = append(rows, hitRow(fs.Lang, h, back))
		}
		distinctRows(rows)
		table, classic = titlesTable(fs.Lang, head, rows), classicRows(rows)
		pages := pagesOf(res.Total, perPage)
		page := func(n int) string {
			return cbData(actFranchise, fs.Source, fs.ExternalID, strconv.Itoa(n), strconv.Itoa(fs.SearchPage))
		}
		mid := actNop // страница одна: раскрывать нечего
		if pages > 1 {
			mid = cbData(actFranchisePages, fs.Source, fs.ExternalID, strconv.Itoa(fs.Page), strconv.Itoa(fs.SearchPage), strconv.Itoa(blockOf(fs.Page)))
		}
		pager = pager3(fs.Lang, fs.Page, res.HasMore, page, mid)
		if fs.Grid && pages > 1 {
			grid = pageGrid(fs.Lang, pages, fs.Page, fs.Block, page, func(b int) string {
				return cbData(actFranchisePages, fs.Source, fs.ExternalID, strconv.Itoa(fs.Page), strconv.Itoa(fs.SearchPage), strconv.Itoa(b))
			})
		}
	}
	if message != "" {
		cells = []spa.RichCell{textCell(message)}
	}
	text := head
	if message != "" {
		text += "\n\n" + message
	}
	v := View{Text: spa.FitText(text, maxText)}
	if table == "" {
		table = resultsTable(head, cells)
	}
	rich := table
	if len(grid) > 0 {
		// развёртка номеров: таблица остаётся, под ней клавиатура номеров; участники и стрелки в клавиатуре скрыты, чтобы вместе с рядом
		// навигации она не выходила за лимиты Telegram
		v.Rich = rich
		v.Rows = append(v.Rows, grid...)
		v.Text = spa.FitText(text+"\n\n"+gridTitle(fs.Lang, fs.Page, pagesOf(res.Total, perPage)), maxText)
		return v
	}
	if len(pager) > 0 {
		rich += spa.RichButtons("center", pager...)
	}
	v.Rich = rich
	v.ClassicOnly = classic
	if len(pager) > 0 {
		v.ClassicOnly = append(v.ClassicOnly, pager)
	}
	if res != nil && (res.Status == apiclient.SearchStatusUnavailable || res.Status == apiclient.SearchStatusRateLimited) && res.Retryable {
		v.Rows = append(v.Rows, row(btn(i18n.T(fs.Lang, "diary.btn_retry"), actFranchise, fs.Source, fs.ExternalID, strconv.Itoa(fs.Page), strconv.Itoa(fs.SearchPage))))
	}
	// «Назад» из состава ведёт на карточку франшизы, откуда его открыли
	return v
}

// mainOnlyButton — переключатель «только основная история»: подпись показывает текущее состояние, нажатие меняет его (данные несут целевое значение).
func mainOnlyButton(lang string, on bool, action string, args ...string) Button {
	state := "diary.state_off"
	if on {
		state = "diary.state_on"
	}
	target := "1"
	if on {
		target = "0"
	}
	data := append(append([]string{}, args[:len(args)-1]...), target, args[len(args)-1])
	b := btn(i18n.T(lang, "diary.btn_main_only", "state", i18n.T(lang, state)), action, data...)
	if on {
		b.Style = styleSuccess
	}
	return b
}

// franchiseCardView — карточка франшизы из поиска, по образцу карточки тайтла: название, сводка по составу (сколько тайтлов, годы, виды, сколько уже в дневнике),
// кнопки «добавить весь состав», «Состав» (список участников) и переключатель «только основная история».
func franchiseCardView(fs franchiseScreen) View {
	res, lang := fs.Result, fs.Lang
	head := fs.SourceName
	if res.Name != nil && *res.Name != "" {
		head = spa.Truncate(*res.Name, 60)
	}
	type line struct{ k, v string }
	lines := []line{{i18n.T(lang, "diary.fr_titles"), strconv.FormatInt(res.Total, 10)}}
	if res.YearFrom != nil {
		years := strconv.Itoa(int(*res.YearFrom))
		if res.YearTo != nil && *res.YearTo != *res.YearFrom {
			years += "–" + strconv.Itoa(int(*res.YearTo))
		}
		lines = append(lines, line{i18n.T(lang, "diary.fr_years"), years})
	}
	if len(res.Kinds) > 0 {
		parts := make([]string, 0, len(res.Kinds))
		for _, k := range res.Kinds {
			parts = append(parts, kindShort(lang, k.Kind)+" "+strconv.FormatInt(k.Count, 10))
		}
		lines = append(lines, line{i18n.T(lang, "diary.fr_kinds"), strings.Join(parts, " · ")})
	}
	lines = append(lines, line{i18n.T(lang, "diary.fr_in_diary"), i18n.T(lang, "diary.fr_in_diary_value", "mine", res.InDiary, "total", res.Total)})
	if res.MainOnly && res.SideTotal > 0 {
		lines = append(lines, line{i18n.T(lang, "diary.fr_hidden"), strconv.FormatInt(res.SideTotal, 10)})
	}
	t := [][]spa.RichCell{{{Text: head, Colspan: 2, Bold: true}}}
	plain := []string{head, ""}
	for _, l := range lines {
		t = append(t, []spa.RichCell{{Text: l.k}, {Text: l.v}})
		plain = append(plain, l.k+": "+l.v)
	}
	text := strings.Join(plain, "\n")
	if a := attributionText(res.Attribution); a != "" {
		text += "\n\n" + a
	}
	v := View{Text: spa.FitText(text, maxText)}
	v.Rich = spa.RichTable(t...)
	if a := attributionText(res.Attribution); a != "" {
		v.Rich += spa.RichParagraph(a)
	}
	page := strconv.Itoa(fs.SearchPage)
	planned := btn(i18n.T(lang, "diary.btn_add_all_planned"), actFranchiseSrcAdd, fs.Source, fs.ExternalID, "p", page)
	planned.Style = stylePrimary
	watching := btn(i18n.T(lang, "diary.btn_add_all_watching"), actFranchiseSrcAdd, fs.Source, fs.ExternalID, "w", page)
	v.Rows = [][]Button{
		row(planned, watching),
		row(btn(i18n.T(lang, "diary.btn_composition"), actFranchise, fs.Source, fs.ExternalID, "1", page)),
		row(mainOnlyButton(lang, res.MainOnly, actMainOnlyCard, fs.Source, fs.ExternalID, page)),
	}
	return v
}

// franchiseWaitView — «Ищу…» на время запроса состава франшизы; выйти назад можно и сейчас.
func franchiseWaitView(lang string, searchPage int) View {
	return View{
		Text: i18n.T(lang, "diary.search_wait_short"),
	}
}
