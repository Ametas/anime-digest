package main

import (
	"fmt"
	"strconv"
	"strings"
	"unicode/utf16"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// Лимиты Telegram: подпись к фото — 1024, текст сообщения — 4096 (в UTF-16 кодовых единицах).
const (
	maxCaption = 1024
	maxText    = 4096
	perPage    = 8
)

// Button — кнопка: либо Data (callback), либо URL.
type Button struct{ Text, Data, URL string }

// View — один экран: текст, ряды кнопок и необязательный постер. Слой чистый (данные → экран) и не знает про Telegram,
// поэтому тестируется без него. Обработчик показывает его правкой одного сообщения.
type View struct {
	Text string
	Rows [][]Button
	// Poster — URL постера; пусто — текстовый экран. Решение «фото или текст» принимает обработчик (постер может не загрузиться).
	Poster string
	// TitleID — тайтл, к которому относится постер (ключ кеша file_id).
	TitleID int64
}

func (v View) Markup() *models.InlineKeyboardMarkup {
	m := &models.InlineKeyboardMarkup{}
	for _, row := range v.Rows {
		var out []models.InlineKeyboardButton
		for _, b := range row {
			if b.URL != "" {
				out = append(out, models.InlineKeyboardButton{Text: b.Text, URL: b.URL})
			} else {
				out = append(out, models.InlineKeyboardButton{Text: b.Text, CallbackData: b.Data})
			}
		}
		m.InlineKeyboard = append(m.InlineKeyboard, out)
	}
	return m
}

func btn(text, action string, args ...string) Button {
	return Button{Text: text, Data: cbData(action, args...)}
}
func row(b ...Button) []Button { return b }

func toMenu(lang string) []Button { return row(btn(i18n.T(lang, "diary.btn_menu"), actMenu)) }

// ---------- вспомогательное ----------

// truncate обрезает по числу рун с многоточием.
func truncate(s string, max int) string {
	r := []rune(strings.TrimSpace(s))
	if len(r) <= max {
		return string(r)
	}
	if max <= 1 {
		return string(r[:max])
	}
	return strings.TrimSpace(string(r[:max-1])) + "…"
}

func utf16Len(s string) int { return len(utf16.Encode([]rune(s))) }

// fitText ограничивает текст `max` UTF-16 единицами (так считает Telegram), обрезая по границе руны.
func fitText(s string, max int) string {
	if utf16Len(s) <= max {
		return s
	}
	var b strings.Builder
	n := 0
	for _, r := range s {
		w := 1
		if r > 0xFFFF {
			w = 2
		}
		if n+w > max-1 {
			break
		}
		b.WriteRune(r)
		n += w
	}
	return strings.TrimSpace(b.String()) + "…"
}

func statusLabel(lang string, status apiclient.Status) string {
	return i18n.T(lang, "diary.status_"+string(status))
}

func kindLabel(lang string, kind *string) string {
	if kind == nil || *kind == "" {
		return ""
	}
	key := "diary.kind_" + *kind
	if l := i18n.T(lang, key); l != key {
		return l
	}
	return strings.ToUpper(*kind)
}

// progressBar — шкала из 10 делений и «14 / 24» (или «14 / ?», если число серий неизвестно).
func progressBar(progress int32, total *int32) string {
	const cells = 10
	filled := 0
	totalText := "?"
	if total != nil && *total > 0 {
		totalText = strconv.Itoa(int(*total))
		filled = int((int64(progress)*cells + int64(*total)/2) / int64(*total))
		if progress > 0 && filled == 0 {
			filled = 1
		}
		filled = min(filled, cells)
	}
	return strings.Repeat("▰", filled) + strings.Repeat("▱", cells-filled) + fmt.Sprintf(" %d / %s", progress, totalText)
}

// ---------- данные карточки ----------

// cardData — всё, что нужно нарисовать карточку; собирается и из карточки каталога, и из ответа дневника.
type cardData struct {
	ID            int64
	Name          string
	NameOrig      string
	Kind          *string
	Year          *int32
	EpisodesTotal *int32
	EpisodesAired int32
	ReleaseStatus string
	Score         *float64
	Poster        *string

	InDiary  bool
	Status   apiclient.Status
	Progress int32
	Rating   *int32
	Note     *string
}

func cardFromTitle(c *apiclient.TitleCard) cardData {
	t := c.Title
	d := cardData{ID: t.Id, Name: t.Name, NameOrig: t.NameOrig, Kind: t.Kind, Year: t.Year, EpisodesTotal: t.EpisodesTotal,
		EpisodesAired: t.EpisodesAired, ReleaseStatus: t.ReleaseStatus, Score: t.Score, Poster: t.PosterUrl}
	if e := c.Entry; e != nil {
		d.InDiary, d.Status, d.Progress, d.Rating, d.Note = true, e.Status, e.Progress, e.Rating, e.Note
	}
	return d
}

func cardFromEntry(e *apiclient.Entry) cardData {
	t := e.Title
	return cardData{ID: t.Id, Name: t.Name, NameOrig: t.NameOrig, Kind: t.Kind, Year: t.Year, EpisodesTotal: t.EpisodesTotal,
		EpisodesAired: t.EpisodesAired, ReleaseStatus: t.ReleaseStatus, Score: t.Score, Poster: t.PosterUrl,
		InDiary: true, Status: e.Status, Progress: e.Progress, Rating: e.Rating, Note: e.Note}
}

func episodesLine(lang string, c cardData) string {
	switch {
	case c.EpisodesTotal != nil && *c.EpisodesTotal > 0 && c.ReleaseStatus == "ongoing" && c.EpisodesAired > 0:
		return i18n.T(lang, "diary.card_episodes_aired", "aired", c.EpisodesAired, "total", *c.EpisodesTotal)
	case c.EpisodesTotal != nil && *c.EpisodesTotal > 0:
		return i18n.T(lang, "diary.card_episodes_known", "total", *c.EpisodesTotal)
	case c.EpisodesAired > 0:
		return i18n.T(lang, "diary.card_episodes_ongoing", "aired", c.EpisodesAired)
	}
	return ""
}

func cardText(lang string, c cardData) string {
	var lines []string
	lines = append(lines, truncate(c.Name, 200))
	if c.NameOrig != "" && !strings.EqualFold(c.NameOrig, c.Name) {
		lines = append(lines, truncate(c.NameOrig, 200))
	}
	var facts []string
	if k := kindLabel(lang, c.Kind); k != "" {
		facts = append(facts, k)
	}
	if c.Year != nil {
		facts = append(facts, strconv.Itoa(int(*c.Year)))
	}
	if e := episodesLine(lang, c); e != "" {
		facts = append(facts, e)
	}
	facts = append(facts, i18n.T(lang, "diary.rel_"+c.ReleaseStatus))
	lines = append(lines, strings.Join(facts, " · "))
	if c.Score != nil {
		lines = append(lines, i18n.T(lang, "diary.card_score", "score", fmt.Sprintf("%.1f", *c.Score)))
	}
	if c.InDiary {
		lines = append(lines, "", i18n.T(lang, "diary.card_status", "status", statusLabel(lang, c.Status)),
			i18n.T(lang, "diary.card_progress", "bar", progressBar(c.Progress, c.EpisodesTotal)))
		if c.Rating != nil {
			lines = append(lines, i18n.T(lang, "diary.card_rating", "rating", *c.Rating))
		}
		if c.Note != nil && *c.Note != "" {
			lines = append(lines, i18n.T(lang, "diary.card_note", "note", truncate(*c.Note, 200)))
		}
	}
	return strings.Join(lines, "\n")
}

type cardOpts struct {
	// JustCompleted — запись только что завершена: поздравление и сразу сетка оценки.
	JustCompleted bool
}

// cardView — карточка тайтла с кнопками. Для тайтла не из дневника — кнопки добавления.
func cardView(lang string, c cardData, back string, o cardOpts) View {
	id := strconv.FormatInt(c.ID, 10)
	text := cardText(lang, c)
	v := View{TitleID: c.ID}
	if c.Poster != nil {
		v.Poster = *c.Poster
	}
	backRow := row(btn(i18n.T(lang, "diary.btn_back"), "x"))
	backRow[0].Data = backCallback(back)
	if o.JustCompleted && c.InDiary {
		v.Text = fitText(i18n.T(lang, "diary.completed")+"\n\n"+text, maxCaption)
		v.Rows = ratingRows(lang, id, back, c.Rating != nil)
		v.Rows = append(v.Rows, row(btn(i18n.T(lang, "diary.rating_skip"), actTitle, id, back)))
		return v
	}
	v.Text = fitText(text, maxCaption)
	if !c.InDiary {
		v.Rows = [][]Button{
			row(btn(i18n.T(lang, "diary.btn_add_planned"), actAdd, id, "p", back), btn(i18n.T(lang, "diary.btn_add_watching"), actAdd, id, "w", back)),
			backRow,
		}
		return v
	}
	var first []Button
	if next, ok := nextEpisode(c); ok {
		first = append(first, btn(i18n.T(lang, "diary.btn_plus_one"), actProgress, id, strconv.Itoa(int(next)), back))
	}
	first = append(first, btn(i18n.T(lang, "diary.btn_status"), actStatusMenu, id, back))
	v.Rows = [][]Button{
		first,
		row(btn(i18n.T(lang, "diary.btn_rate"), actRateMenu, id, back), btn(i18n.T(lang, "diary.btn_note"), actNoteAsk, id, back)),
		row(btn(i18n.T(lang, "diary.btn_remove"), actDelAsk, id, back)),
		backRow,
	}
	return v
}

// nextEpisode — целевой прогресс для «+1»: текущий + 1 (а не «прибавь»). Кнопки нет, когда известное число серий
// уже достигнуто; тонкости (вышла ли серия) решает API, бот лишь показывает его ответ.
func nextEpisode(c cardData) (int32, bool) {
	next := c.Progress + 1
	if c.EpisodesTotal != nil && *c.EpisodesTotal > 0 && next > *c.EpisodesTotal {
		return 0, false
	}
	return next, true
}

func ratingRows(lang, id, back string, hasRating bool) [][]Button {
	var rows [][]Button
	for start := 1; start <= 10; start += 5 {
		var r []Button
		for n := start; n < start+5; n++ {
			r = append(r, btn(strconv.Itoa(n), actRateSet, id, strconv.Itoa(n), back))
		}
		rows = append(rows, r)
	}
	if hasRating {
		rows = append(rows, row(btn(i18n.T(lang, "diary.rating_clear"), actRateSet, id, "0", back)))
	}
	return rows
}

func ratingView(lang string, c cardData, back string) View {
	id := strconv.FormatInt(c.ID, 10)
	v := View{TitleID: c.ID, Text: fitText(i18n.T(lang, "diary.rating_pick")+"\n\n"+cardText(lang, c), maxCaption)}
	if c.Poster != nil {
		v.Poster = *c.Poster
	}
	v.Rows = append(ratingRows(lang, id, back, c.Rating != nil), row(btn(i18n.T(lang, "diary.btn_back"), actTitle, id, back)))
	return v
}

var statusOrder = []apiclient.Status{apiclient.Watching, apiclient.Planned, apiclient.Completed, apiclient.OnHold, apiclient.Dropped}

func statusView(lang string, c cardData, back string) View {
	id := strconv.FormatInt(c.ID, 10)
	v := View{TitleID: c.ID, Text: fitText(i18n.T(lang, "diary.status_pick")+"\n\n"+cardText(lang, c), maxCaption)}
	if c.Poster != nil {
		v.Poster = *c.Poster
	}
	for _, s := range statusOrder {
		mark := ""
		if s == c.Status {
			mark = "● "
		}
		v.Rows = append(v.Rows, row(btn(mark+statusLabel(lang, s), actStatusSet, id, statusCode(string(s)), back)))
	}
	v.Rows = append(v.Rows, row(btn(i18n.T(lang, "diary.btn_back"), actTitle, id, back)))
	return v
}

func confirmView(lang, textKey string, c cardData, yesLabelKey, yesAction, back string) View {
	id := strconv.FormatInt(c.ID, 10)
	v := View{TitleID: c.ID, Text: fitText(i18n.T(lang, textKey, "name", truncate(c.Name, 100)), maxCaption)}
	if c.Poster != nil {
		v.Poster = *c.Poster
	}
	v.Rows = [][]Button{
		row(btn(i18n.T(lang, yesLabelKey), yesAction, id, back)),
		row(btn(i18n.T(lang, "diary.btn_cancel"), actTitle, id, back)),
	}
	return v
}

func notePromptView(lang string, c cardData, back string) View {
	id := strconv.FormatInt(c.ID, 10)
	rows := [][]Button{}
	if c.Note != nil && *c.Note != "" {
		rows = append(rows, row(btn(i18n.T(lang, "diary.btn_note_clear"), actNoteClear, id, back)))
	}
	rows = append(rows, row(btn(i18n.T(lang, "diary.btn_cancel"), actTitle, id, back)))
	// Экран ввода текстовый: фото с подписью-приглашением ни к чему.
	return View{Text: i18n.T(lang, "diary.note_prompt", "name", truncate(c.Name, 100)), Rows: rows}
}

// ---------- меню, списки, поиск ----------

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
		}
		counts := map[apiclient.Status]int64{
			apiclient.Watching: s.Counts.Watching, apiclient.Planned: s.Counts.Planned, apiclient.Completed: s.Counts.Completed,
			apiclient.OnHold: s.Counts.OnHold, apiclient.Dropped: s.Counts.Dropped,
		}
		var line []Button
		for _, st := range statusOrder {
			label := fmt.Sprintf("%s (%d)", statusLabel(lang, st), counts[st])
			line = append(line, btn(label, actList, statusCode(string(st)), "r", "1"))
			if len(line) == 2 {
				rows = append(rows, line)
				line = nil
			}
		}
		if len(line) > 0 {
			rows = append(rows, line)
		}
	}
	rows = append(rows,
		row(btn(i18n.T(lang, "diary.btn_search"), actSearchAsk), btn(i18n.T(lang, "diary.btn_stats"), actStats, "a")),
		row(btn(i18n.T(lang, "diary.btn_import"), actImport), btn(i18n.T(lang, "diary.btn_settings"), actSettings)),
	)
	return View{Text: text, Rows: rows}
}

func searchPromptView(lang string) View {
	return View{Text: i18n.T(lang, "diary.search_prompt"), Rows: [][]Button{toMenu(lang)}}
}

func searchLine(lang string, it apiclient.SearchItem) string {
	parts := []string{truncate(it.Name, 40)}
	if k := kindLabel(lang, it.Kind); k != "" {
		parts = append(parts, k)
	}
	if it.Year != nil {
		parts = append(parts, strconv.Itoa(int(*it.Year)))
	}
	mark := ""
	if it.InDiary != nil {
		mark = i18n.T(lang, "diary.in_diary_mark")
	}
	return mark + strings.Join(parts, " · ")
}

func searchResultsView(lang, query string, p *apiclient.SearchPage, pageNo int) View {
	if len(p.Items) == 0 {
		return View{Text: fitText(i18n.T(lang, "diary.search_empty", "q", truncate(query, 60)), maxText),
			Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_search"), actSearchAsk)), toMenu(lang)}}
	}
	v := View{Text: fitText(i18n.T(lang, "diary.search_title", "q", truncate(query, 60)), maxText)}
	back := backSearch(pageNo)
	for _, it := range p.Items {
		v.Rows = append(v.Rows, row(btn(searchLine(lang, it), actTitle, strconv.FormatInt(it.Id, 10), back)))
	}
	if nav := pagerRow(lang, pageNo, p.HasMore, func(n int) string { return cbData(actSearchPg, strconv.Itoa(n)) }); nav != nil {
		v.Rows = append(v.Rows, nav)
	}
	v.Rows = append(v.Rows, row(btn(i18n.T(lang, "diary.btn_search"), actSearchAsk), btn(i18n.T(lang, "diary.btn_menu"), actMenu)))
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

// listView — список записей одного статуса (status == "" — все): вкладки, 8 записей, сортировка, страницы.
func listView(lang, status, sort string, pageNo int, p *apiclient.EntryPage, s *apiclient.Summary) View {
	title := i18n.T(lang, "diary.btn_all")
	if status != "" {
		title = statusLabel(lang, apiclient.Status(status))
	}
	count := int64(len(p.Items))
	if s != nil {
		count = s.Total
		if status != "" {
			count = countFor(s, apiclient.Status(status))
		}
	}
	text := i18n.T(lang, "diary.list_title", "status", title, "count", count) + " · " + i18n.T(lang, "diary.sort_title_"+sort)
	v := View{}
	if len(p.Items) == 0 {
		text += "\n\n" + i18n.T(lang, "diary.list_empty")
	}
	v.Text = fitText(text, maxText)
	code := statusCode(status)
	if status == "" {
		code = "a"
	}
	back := backList(status, sort, pageNo)
	for _, e := range p.Items {
		label := fmt.Sprintf("%s · %s", truncate(e.Title.Name, 36), shortProgress(e))
		v.Rows = append(v.Rows, row(btn(label, actTitle, strconv.FormatInt(e.Title.Id, 10), back)))
	}
	if nav := pagerRow(lang, pageNo, p.NextCursor != nil, func(n int) string { return cbData(actList, code, sort, strconv.Itoa(n)) }); nav != nil {
		v.Rows = append(v.Rows, nav)
	}
	other, otherLabel := "n", "diary.sort_name"
	if sort == "n" {
		other, otherLabel = "r", "diary.sort_recent"
	}
	v.Rows = append(v.Rows, row(btn(i18n.T(lang, otherLabel), actList, code, other, "1")))
	v.Rows = append(v.Rows, tabsRow(lang, code, sort)...)
	v.Rows = append(v.Rows, toMenu(lang))
	return v
}

func shortProgress(e apiclient.Entry) string {
	total := "?"
	if e.Title.EpisodesTotal != nil && *e.Title.EpisodesTotal > 0 {
		total = strconv.Itoa(int(*e.Title.EpisodesTotal))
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

// tabsRow — вкладки статусов; активная помечена точкой.
func tabsRow(lang, activeCode, sort string) [][]Button {
	codes := []string{"a", "w", "p", "c", "h", "d"}
	label := func(code string) string {
		name := i18n.T(lang, "diary.btn_all")
		if code != "a" {
			name = statusLabel(lang, apiclient.Status(statusCodes[code]))
		}
		if code == activeCode {
			return "● " + name
		}
		return name
	}
	var rows [][]Button
	for i := 0; i < len(codes); i += 3 {
		var r []Button
		for _, code := range codes[i : i+3] {
			r = append(r, btn(label(code), actList, code, sort, "1"))
		}
		rows = append(rows, r)
	}
	return rows
}

func simpleView(text string, rows ...[]Button) View {
	return View{Text: fitText(text, maxText), Rows: rows}
}

func helpView(lang string) View {
	return simpleView(i18n.T(lang, "diary.help"), toMenu(lang))
}

// humanTime — «3 д 5 ч», «4 ч 20 мин» или «35 мин».
func humanTime(lang string, minutes int64) string {
	switch {
	case minutes >= 24*60:
		return i18n.T(lang, "diary.time_dh", "days", minutes/(24*60), "hours", (minutes%(24*60))/60)
	case minutes >= 60:
		return i18n.T(lang, "diary.time_h", "hours", minutes/60, "minutes", minutes%60)
	}
	return i18n.T(lang, "diary.time_m", "minutes", minutes)
}

// statsView — статистика за период; переключатель периода и меню.
func statsView(lang string, st *apiclient.Stats) View {
	period, titleKey := "a", "diary.stats_title_all"
	if st.Period == apiclient.Year {
		period, titleKey = "y", "diary.stats_title_year"
	}
	lines := []string{i18n.T(lang, titleKey)}
	if st.Total == 0 {
		lines = append(lines, "", i18n.T(lang, "diary.stats_empty"))
	} else {
		var parts []string
		for _, s := range statusOrder {
			if n := countFor(&apiclient.Summary{Counts: st.ByStatus}, s); n > 0 {
				parts = append(parts, fmt.Sprintf("%s %d", strings.ToLower(statusLabel(lang, s)), n))
			}
		}
		lines = append(lines, "",
			i18n.T(lang, "diary.stats_titles", "total", st.Total, "statuses", strings.Join(parts, " · ")),
			i18n.T(lang, "diary.stats_episodes", "episodes", st.Episodes),
			i18n.T(lang, "diary.stats_time", "time", humanTime(lang, st.Minutes)))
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
				g = append(g, fmt.Sprintf("%s (%d)", truncate(x.Name, 30), x.Count))
			}
			lines = append(lines, "", i18n.T(lang, "diary.stats_genres", "genres", strings.Join(g, ", ")))
		}
	}
	label := func(code, key string) Button {
		text := i18n.T(lang, key)
		if code == period {
			text = "● " + text
		}
		return btn(text, actStats, code)
	}
	return View{
		Text: fitText(strings.Join(lines, "\n"), maxText),
		Rows: [][]Button{row(label("a", "diary.btn_period_all"), label("y", "diary.btn_period_year")), toMenu(lang)},
	}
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

// settingsView — флаги модуля и ссылка на общие настройки в боте-хабе. Кнопки несут целевое значение флага.
func settingsView(lang string, st *apiclient.DiarySettings, hubURL string) View {
	state := func(on bool) string {
		if on {
			return i18n.T(lang, "diary.on")
		}
		return i18n.T(lang, "diary.off")
	}
	b2i := func(on bool) string {
		if on {
			return "1"
		}
		return "0"
	}
	pubKey, notifyKey := "diary.btn_public_on", "diary.btn_notify_on"
	if st.ListPublic {
		pubKey = "diary.btn_public_off"
	}
	if st.NotifyNewEpisodes {
		notifyKey = "diary.btn_notify_off"
	}
	text := strings.Join([]string{
		i18n.T(lang, "diary.settings_title"), "",
		i18n.T(lang, "diary.settings_public", "state", state(st.ListPublic)),
		i18n.T(lang, "diary.settings_notify", "state", state(st.NotifyNewEpisodes)), "",
		i18n.T(lang, "diary.settings_note"),
		i18n.T(lang, "diary.settings_general"),
	}, "\n")
	rows := [][]Button{
		row(btn(i18n.T(lang, pubKey), actSetFlag, "p", b2i(!st.ListPublic))),
		row(btn(i18n.T(lang, notifyKey), actSetFlag, "n", b2i(!st.NotifyNewEpisodes))),
	}
	if hubURL != "" {
		rows = append(rows, row(Button{Text: i18n.T(lang, "diary.btn_hub_settings"), URL: hubURL}))
	}
	rows = append(rows, toMenu(lang))
	return View{Text: fitText(text, maxText), Rows: rows}
}

// ---------- импорт ----------

func importSourceView(lang string) View {
	return View{
		Text: i18n.T(lang, "diary.import_title") + "\n\n" + i18n.T(lang, "diary.import_source"),
		Rows: [][]Button{
			row(btn(i18n.T(lang, "diary.btn_src_shiki"), actImportSrc)),
			row(btn(i18n.T(lang, "diary.btn_src_mal"), actImportSoon)),
			toMenu(lang),
		},
	}
}

func importAskView(lang string) View {
	return View{
		Text: i18n.T(lang, "diary.import_nick"),
		Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_cancel"), actImport))},
	}
}

func importFinished(j *apiclient.ImportJob) bool { return j.Status == "done" || j.Status == "failed" }

// importView — прогресс «120/340» и итоговый отчёт одной функцией: экран зависит только от состояния задачи.
func importView(lang string, j *apiclient.ImportJob, buyPro [][]Button) View {
	id := j.Id.String()
	nick := truncate(j.Username, 40)
	if j.Status == "failed" {
		key := "diary.import_err_" + derefStr(j.Error)
		text := i18n.T(lang, key, "nick", nick)
		if text == key {
			text = i18n.T(lang, "diary.import_err_generic")
		}
		return View{Text: fitText(text, maxText), Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_retry_import"), actImportSrc)), toMenu(lang)}}
	}
	var lines []string
	if j.Status == "done" {
		lines = append(lines, i18n.T(lang, "diary.import_done", "nick", nick))
	} else {
		lines = append(lines, i18n.T(lang, "diary.import_running", "nick", nick))
	}
	switch {
	case j.Total == 0:
		lines = append(lines, "", i18n.T(lang, "diary.import_loading"))
	default:
		bar := progressBar(j.Processed, &j.Total)
		lines = append(lines, "", i18n.T(lang, "diary.import_progress", "bar", bar))
	}
	lines = append(lines, i18n.T(lang, "diary.import_counts", "added", j.Added, "skipped", j.Skipped, "adult", j.SkippedAdult, "notfound", j.NotFound))
	rows := [][]Button{}
	if j.OverLimit > 0 {
		lines = append(lines, "", i18n.T(lang, "diary.import_over", "over", j.OverLimit), i18n.T(lang, "diary.import_over_hint"))
		rows = append(rows, buyPro...)
	}
	if j.Status == "done" {
		if j.Added > 0 {
			rows = append(rows, row(btn(i18n.T(lang, "diary.btn_my_lists"), actList, "a", "r", "1")))
		}
	} else {
		rows = append(rows, row(btn(i18n.T(lang, "diary.btn_refresh"), actImportRef, id)))
	}
	rows = append(rows, toMenu(lang))
	return View{Text: fitText(strings.Join(lines, "\n"), maxText), Rows: rows}
}

func derefStr(s *string) string {
	if s == nil {
		return ""
	}
	return *s
}
