package main

import (
	"fmt"
	"strconv"
	"strings"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// statsPeriods и statsSections — переключатели панели статистики: период (всё время · год · месяц) и раздел (обзор · оценки · жанры · динамика).
var (
	statsPeriods  = []struct{ Code, Key string }{{"a", "diary.btn_period_all"}, {"y", "diary.btn_period_year"}, {"m", "diary.btn_period_month"}}
	statsSections = []struct{ Code, Key string }{{"o", "diary.stats_sec_overview"}, {"r", "diary.stats_sec_ratings"}, {"g", "diary.stats_sec_genres"}, {"d", "diary.stats_sec_dynamics"}}
)

// statsBar — столбик из блоков, длина пропорциональна максимуму (у ненулевого значения не короче одного блока).
func statsBar(n, max int64, width int) string {
	if n <= 0 || max <= 0 {
		return ""
	}
	k := int((n*int64(width) + max/2) / max)
	return strings.Repeat("▰", min(max64(k, 1), width))
}

func max64(a, b int) int {
	if a > b {
		return a
	}
	return b
}

// monthLabel — «ноя 2026» из `2026-11`.
func monthLabel(lang, ym string) string {
	t, err := time.Parse("2006-01", ym)
	if err != nil {
		return ym
	}
	return i18n.T(lang, "diary.month_"+strconv.Itoa(int(t.Month()))) + " " + strconv.Itoa(t.Year())
}

// statsView — панель статистики в сообщении: заголовок, переключатели периода и раздела (кнопки внутри сообщения, активные зелёные), разделитель и тело
// выбранного раздела таблицей со столбиками из блоков. Названия жанров, оценки и статусы — кнопки: они открывают дневник с этим фильтром.
// Без Rich остаётся текстовая сводка и те же переключатели обычной клавиатурой.
func statsView(lang string, st *apiclient.Stats, section string, ex ...listExtra) View {
	media, sections := sectionOr(first(ex).Media), first(ex).Sections
	period, titleKey := "a", "diary.stats_title_all"
	switch st.Period {
	case apiclient.Year:
		period, titleKey = "y", "diary.stats_title_year"
	case apiclient.Month:
		period, titleKey = "m", "diary.stats_title_month"
	}
	if !validStatsSection(section) {
		section = "o"
	}
	chips := func(items []struct{ Code, Key string }, active string, data func(code string) []string) []Button {
		var out []Button
		for _, it := range items {
			a := data(it.Code)
			b := btn(i18n.T(lang, it.Key), actStatsView, a...)
			if it.Code == active {
				b.Style = styleSuccess
			}
			out = append(out, b)
		}
		return out
	}
	periodRow := chips(statsPeriods, period, func(code string) []string { return []string{inSection(media, code), section} })
	sectionRow := chips(statsSections, section, func(code string) []string { return []string{inSection(media, period), code} })

	var rich strings.Builder
	rich.WriteString(spa.RichParagraph(i18n.T(lang, titleKey)))
	var sectionSwitch []Button
	if sections {
		sectionSwitch = mediaRow(lang, media, func(m apiclient.MediaType) string { return cbData(actStatsView, inSection(m, period), section) })
		rich.WriteString(spa.RichButtons("center", sectionSwitch...))
	}
	rich.WriteString(spa.RichButtons("center", periodRow...))
	rich.WriteString(spa.RichButtons("center", sectionRow...))
	rich.WriteString(spa.RichDivider)
	if st.Total == 0 {
		rich.WriteString(spa.RichParagraph(words(lang, media, "diary.stats_empty")))
	} else {
		rich.WriteString(statsBody(lang, media, st, section))
	}
	v := View{Text: spa.FitText(statsText(lang, media, st, titleKey), maxText), Rich: rich.String()}
	v.Inline = [][]Button{periodRow, sectionRow}
	if sectionSwitch != nil {
		v.Inline = append([][]Button{sectionSwitch}, v.Inline...)
	}
	return v
}

func statsBody(lang string, media apiclient.MediaType, st *apiclient.Stats, section string) string {
	two := func(rows ...[]spa.RichCell) string { return spa.RichTable(rows...) }
	label := func(k, v string) []spa.RichCell {
		return []spa.RichCell{{Text: k, Bold: true}, textCell(v)}
	}
	switch section {
	case "r":
		var max int64
		for _, n := range st.RatingDistribution {
			max = maxInt64(max, n)
		}
		var rows [][]spa.RichCell
		for i := len(st.RatingDistribution) - 1; i >= 0; i-- {
			if n := st.RatingDistribution[i]; n > 0 {
				b := btn(strconv.Itoa(i+1), actStatsDrill, inSection(media, "r"), strconv.Itoa(i+1))
				rows = append(rows, []spa.RichCell{buttonCell(b), textCell(statsBar(n, max, 8) + " " + strconv.FormatInt(n, 10))})
			}
		}
		if len(rows) == 0 {
			return spa.RichParagraph(i18n.T(lang, "diary.stats_no_ratings"))
		}
		out := two(rows...)
		if st.AvgRating != nil {
			out += spa.RichParagraph(i18n.T(lang, "diary.stats_avg", "avg", fmt.Sprintf("%.1f", *st.AvgRating)))
		}
		return out
	case "g":
		var max int64
		for _, g := range st.TopGenres {
			max = maxInt64(max, g.Count)
		}
		var rows [][]spa.RichCell
		for _, g := range st.TopGenres {
			b := btn(spa.Truncate(g.Name, 24), actStatsDrill, inSection(media, "g"), strconv.FormatInt(g.Id, 10))
			rows = append(rows, []spa.RichCell{buttonCell(b), textCell(statsBar(g.Count, max, 8) + " " + strconv.FormatInt(g.Count, 10))})
		}
		if len(rows) == 0 {
			return spa.RichParagraph(words(lang, media, "diary.stats_no_genres"))
		}
		return two(rows...)
	case "d":
		var max int64
		for _, m := range st.ByMonth {
			max = maxInt64(max, m.Episodes)
		}
		var rows [][]spa.RichCell
		for _, m := range st.ByMonth {
			bar := statsBar(m.Episodes, max, 8)
			rows = append(rows, []spa.RichCell{textCell(monthLabel(lang, m.Month)), textCell(strings.TrimSpace(bar + " " + strconv.FormatInt(m.Episodes, 10))), textCell(i18n.T(lang, "diary.stats_done", "n", m.Completed))})
		}
		return two(rows...)
	}
	// обзор: сводка и статусы с переходом в список
	rows := [][]spa.RichCell{
		label(i18n.T(lang, "diary.stats_l_titles"), strconv.FormatInt(st.Total, 10)),
		label(words(lang, media, "diary.stats_l_episodes"), strconv.FormatInt(st.Episodes, 10)),
	}
	if st.Volumes != nil { // у манги вместо времени — тома: сколько читают главу, источники не знают
		rows = append(rows, label(i18n.T(lang, "diary.stats_l_volumes"), strconv.FormatInt(*st.Volumes, 10)))
	} else {
		rows = append(rows, label(i18n.T(lang, "diary.stats_l_time"), "≈ "+humanTime(lang, st.Minutes)))
	}
	if st.AvgRating != nil {
		rows = append(rows, label(i18n.T(lang, "diary.stats_l_avg"), fmt.Sprintf("%.1f", *st.AvgRating)))
	}
	out := two(rows...)
	var max int64
	sum := &apiclient.Summary{Counts: st.ByStatus}
	for _, s := range statusOrder {
		max = maxInt64(max, countFor(sum, s))
	}
	var statusRows [][]spa.RichCell
	for _, s := range statusOrder {
		if n := countFor(sum, s); n > 0 {
			b := btn(statusIn(lang, media, s), actStatsDrill, inSection(media, "s"), statusCode(string(s)))
			statusRows = append(statusRows, []spa.RichCell{buttonCell(b), textCell(statsBar(n, max, 8) + " " + strconv.FormatInt(n, 10))})
		}
	}
	return out + two(statusRows...)
}

func maxInt64(a, b int64) int64 {
	if a > b {
		return a
	}
	return b
}

// statsText — текстовая сводка (запасной вариант без Rich).
func statsText(lang string, media apiclient.MediaType, st *apiclient.Stats, titleKey string) string {
	lines := []string{i18n.T(lang, titleKey)}
	if st.Total == 0 {
		lines = append(lines, "", words(lang, media, "diary.stats_empty"))
	} else {
		var parts []string
		for _, s := range statusOrder {
			if n := countFor(&apiclient.Summary{Counts: st.ByStatus}, s); n > 0 {
				parts = append(parts, fmt.Sprintf("%s %d", strings.ToLower(statusIn(lang, media, s)), n))
			}
		}
		lines = append(lines, "",
			i18n.T(lang, "diary.stats_titles", "total", st.Total, "statuses", strings.Join(parts, " · ")),
			words(lang, media, "diary.stats_episodes", "episodes", st.Episodes))
		if st.Volumes != nil {
			lines = append(lines, i18n.T(lang, "diary.stats_volumes", "volumes", *st.Volumes))
		} else {
			lines = append(lines, i18n.T(lang, "diary.stats_time", "time", humanTime(lang, st.Minutes)))
		}
		if st.AvgRating != nil {
			lines = append(lines, i18n.T(lang, "diary.stats_avg", "avg", fmt.Sprintf("%.1f", *st.AvgRating)))
		}
		if bars := ratingBars(st.RatingDistribution); len(bars) > 0 {
			lines = append(lines, "", i18n.T(lang, "diary.stats_ratings"))
			lines = append(lines, bars...)
		}
		if len(st.TopGenres) > 0 {
			var g []string
			for _, x := range st.TopGenres {
				g = append(g, fmt.Sprintf("%s (%d)", spa.Truncate(x.Name, 30), x.Count))
			}
			lines = append(lines, "", i18n.T(lang, "diary.stats_genres", "genres", strings.Join(g, ", ")))
		}
	}
	return strings.Join(lines, "\n")
}

// ratingBars — столбики распределения оценок (только непустые, от высокой к низкой), длина пропорциональна максимуму.
func ratingBars(dist []int64) []string {
	var max int64
	for _, n := range dist {
		if n > max {
			max = n
		}
	}
	var out []string
	for i := len(dist) - 1; i >= 0; i-- {
		n := dist[i]
		if n == 0 {
			continue
		}
		width := int((n*10 + max - 1) / max)
		out = append(out, fmt.Sprintf("%2d %s %d", i+1, strings.Repeat("▰", width), n))
	}
	return out
}
