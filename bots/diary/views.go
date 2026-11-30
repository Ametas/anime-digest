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

// Цвета кнопок Telegram: danger — красная (необратимое действие), primary — синяя (текущий выбор).
const (
	styleDanger  = "danger"
	stylePrimary = "primary"
	// success — зелёная: тайтл уже в дневнике (вместо галочки в тексте).
	styleSuccess = "success"
)

const (
	maxCaption = spa.MaxCaption
	maxText    = spa.MaxText
	perPage    = 8
	// listPerPage — сколько записей на странице списка дневника (таблица из двух колонок).
	listPerPage = 10
)

// Button и View — общие типы экранов (libs/go/spa): слой экранов чистый (данные → экран) и не знает про Telegram.
type (
	Button = spa.Button
	View   = spa.View
)

func btn(text, action string, args ...string) Button {
	return Button{Text: text, Data: cbData(action, args...)}
}
func row(b ...Button) []Button { return b }

func toMenu(lang string) []Button { return row(btn(i18n.T(lang, "diary.btn_menu"), actMenu)) }

// ---------- вспомогательное ----------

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
	// DubAvailable — у тайтла есть русская озвучка и подписка на её выход возможна; DubSubscribed — пользователь подписан.
	DubAvailable, DubSubscribed bool
	// SourceName — название источника для карточки результата поиска (пусто — прежняя подпись карточки каталога).
	SourceName string
	// Sources — названия источников, давших данные тайтла каталога (пусто — прежняя подпись «Shikimori»).
	Sources []string
	// SourceEdit — кнопка-карандаш рядом с подписью источников (смена источника данных); nil у карточки результата поиска.
	SourceEdit *Button
	// FranchiseID — франшиза каталога, в которой не меньше двух тайтлов: по ней открывается экран франшизы (nil — кнопки нет).
	FranchiseID *int64
	// Neighbors — соседи записи по франшизе для кнопок «Пред / След» (nil — не запрашивались).
	Neighbors *apiclient.EntryNeighbors

	InDiary  bool
	Status   apiclient.Status
	Progress int32
	Rating   *int32
	Note     *string
}

func sourceNames(src []apiclient.TitleSource) []string {
	out := make([]string, 0, len(src))
	for _, s := range src {
		out = append(out, s.Name)
	}
	return out
}

func cardFromTitle(c *apiclient.TitleCard) cardData {
	t := c.Title
	d := cardData{ID: t.Id, Name: t.Name, NameOrig: t.NameOrig, Kind: t.Kind, Year: t.Year, EpisodesTotal: t.EpisodesTotal,
		EpisodesAired: t.EpisodesAired, ReleaseStatus: t.ReleaseStatus, Score: t.Score, Poster: t.PosterUrl,
		DubAvailable: c.DubSubscriptionAvailable, DubSubscribed: c.DubSubscribed, Sources: sourceNames(t.Sources), FranchiseID: t.FranchiseId}
	if e := c.Entry; e != nil {
		d.InDiary, d.Status, d.Progress, d.Rating, d.Note = true, e.Status, e.Progress, e.Rating, e.Note
	}
	return d
}

func cardFromEntry(e *apiclient.Entry) cardData {
	t := e.Title
	return cardData{ID: t.Id, Name: t.Name, NameOrig: t.NameOrig, Kind: t.Kind, Year: t.Year, EpisodesTotal: t.EpisodesTotal,
		EpisodesAired: t.EpisodesAired, ReleaseStatus: t.ReleaseStatus, Score: t.Score, Poster: t.PosterUrl,
		InDiary: true, Status: e.Status, Progress: e.Progress, Rating: e.Rating, Note: e.Note, Sources: sourceNames(t.Sources), FranchiseID: t.FranchiseId}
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

type cardOpts struct {
	// JustCompleted — запись только что завершена: поздравление и сразу сетка оценки.
	JustCompleted bool
}

// cardView — карточка тайтла с кнопками. Для тайтла не из дневника — кнопки добавления.
func cardView(lang string, c cardData, back string, o cardOpts) View {
	id := strconv.FormatInt(c.ID, 10)
	if c.ID > 0 && c.SourceName == "" && !(o.JustCompleted && c.InDiary) {
		// у тайтла каталога источник данных можно сменить (личный приоритет источника): карандаш у подписи источников
		c.SourceEdit = &Button{Text: i18n.T(lang, "diary.btn_edit"), Data: cbData(actSourcePick, id, back)}
	}
	head := ""
	var inline [][]Button // один ряд из пяти кнопок: в rich встроен в карточку, без rich — первый ряд клавиатуры
	if o.JustCompleted && c.InDiary {
		head = i18n.T(lang, "diary.completed")
	} else if c.InDiary {
		inline = append(inline, episodeRow(lang, c, id, back))
	}
	var edit *cardEdit
	if c.InDiary && !o.JustCompleted {
		pencil := i18n.T(lang, "diary.btn_edit")
		edit = &cardEdit{
			Status: Button{Text: pencil, Data: cbData(actStatusMenu, id, back)},
			Rate:   Button{Text: pencil, Data: cbData(actRateMenu, id, back)},
			Note:   Button{Text: pencil, Data: cbData(actNoteAsk, id, back)},
		}
	}
	v := cardScreen(lang, c, head, inline, edit)
	backRow := row(btn(i18n.T(lang, "diary.btn_back"), "x"))
	backRow[0].Data = backCallback(back)
	if o.JustCompleted && c.InDiary {
		v.Rows = ratingRows(lang, id, back, c.Rating != nil)
		v.Rows = append(v.Rows, row(btn(i18n.T(lang, "diary.rating_skip"), actTitle, id, back)))
		return v
	}
	if c.SourceEdit != nil {
		// без Rich: тот же выбор источника обычной кнопкой (в Rich — карандаш в подписи источников)
		v.ClassicOnly = append(v.ClassicOnly, row(btn(i18n.T(lang, "diary.btn_source"), actSourcePick, id, back)))
	}
	if !c.InDiary {
		v.Rows = [][]Button{
			row(btn(i18n.T(lang, "diary.btn_add_planned"), actAdd, id, "p", back), btn(i18n.T(lang, "diary.btn_add_watching"), actAdd, id, "w", back)),
		}
		v.Rows = appendNotify(lang, v.Rows, c, id, back)
		v.Rows = appendDub(lang, v.Rows, c, id, back)
		v.Rows = appendFranchise(lang, v.Rows, c)
		v.Rows = appendShare(lang, v.Rows, c, id, back)
		v.Rows = append(v.Rows, backRow)
		return v
	}
	remove := btn(i18n.T(lang, "diary.btn_remove"), actDelAsk, id, back)
	remove.Style = styleDanger
	// В rich статус, оценка и заметка правятся кнопками «Изм.» в таблицах; без rich те же действия — обычные кнопки.
	// Оценки и заметки нет — их добавляют кнопки «Оценить» и «Добавить заметку» в одном ряду под карточкой; появились — кнопки пропадают, а значения
	// показываются таблицами с кнопкой изменения. Без rich изменение уже выставленного — обычные кнопки «Оценка» и «Заметка».
	var classicEdit []Button
	if c.Rating != nil {
		classicEdit = append(classicEdit, btn(i18n.T(lang, "diary.btn_rate"), actRateMenu, id, back))
	}
	if c.Note != nil && *c.Note != "" {
		classicEdit = append(classicEdit, btn(i18n.T(lang, "diary.btn_note"), actNoteAsk, id, back))
	}
	classic := [][]Button{row(btn(i18n.T(lang, "diary.btn_status"), actStatusMenu, id, back))}
	if len(classicEdit) > 0 {
		classic = append(classic, classicEdit)
	}
	v.ClassicOnly = append(classic, v.ClassicOnly...)
	// Порядок рядов: переходы по франшизе, «Оценить / Добавить заметку», дополнительные действия (уведомления, озвучка, франшиза), «Удалить», «Назад»:
	// «Удалить» всегда стоит прямо над «Назад».
	if nav := navRow(lang, c, back); nav != nil {
		v.Rows = append(v.Rows, nav)
	}
	var add []Button
	if c.Rating == nil {
		add = append(add, btn(i18n.T(lang, "diary.btn_rate_add"), actRateMenu, id, back))
	}
	if c.Note == nil || *c.Note == "" {
		add = append(add, btn(i18n.T(lang, "diary.btn_note_add"), actNoteAsk, id, back))
	}
	if len(add) > 0 {
		v.Rows = append(v.Rows, add)
	}
	v.Rows = appendNotify(lang, v.Rows, c, id, back)
	v.Rows = appendDub(lang, v.Rows, c, id, back)
	v.Rows = appendFranchise(lang, v.Rows, c)
	v.Rows = appendShare(lang, v.Rows, c, id, back)
	v.Rows = append(v.Rows, row(remove), backRow)
	return v
}

// episodeRow — управление просмотром одним рядом из пяти кнопок: «С нуля · −1 · Серия · +1 · Просмотрено». Крайние зеркальны: «С нуля» и «Просмотрено»
// переводят запись в начало и в конец, «−1» и «+1» двигают на серию, «Серия» просит ввести номер. Кнопки, которым сейчас некуда вести (в начале нет «−1»
// и «С нуля», в конце — «+1», у просмотренного — «Просмотрено»), остаются на месте и ничего не делают (`nop`): ряд не прыгает.
func episodeRow(lang string, c cardData, id, back string) []Button {
	inert := func(key string) Button { return Button{Text: i18n.T(lang, key), Data: actNop} }
	fromStart, minus, plus, watched := inert("diary.btn_from_start"), inert("diary.btn_minus_one"), inert("diary.btn_plus_one"), inert("diary.btn_watched")
	if c.Progress > 0 {
		fromStart = btn(i18n.T(lang, "diary.btn_from_start"), actResetAsk, id, back) // с подтверждением: прогресс и даты пропадут
		minus = btn(i18n.T(lang, "diary.btn_minus_one"), actProgress, id, strconv.Itoa(int(c.Progress-1)), back)
	}
	if next, ok := nextEpisode(c); ok {
		plus = btn(i18n.T(lang, "diary.btn_plus_one"), actProgress, id, strconv.Itoa(int(next)), back)
	}
	if c.Status != apiclient.Completed {
		watched = btn(i18n.T(lang, "diary.btn_watched"), actStatusSet, id, "c", back) // прогресс на максимум решает API
	}
	episode := btn(i18n.T(lang, "diary.btn_episode"), actEpisodeAsk, id, back)
	return []Button{fromStart, minus, episode, plus, watched}
}

// navRow — переходы между записями дневника внутри франшизы: «Пред · 2 / 5 · След». Только если у пользователя в франшизе не меньше двух записей;
// у крайней записи нужная кнопка остаётся и ничего не делает. Это ряд клавиатуры под сообщением, не часть карточки.
func navRow(lang string, c cardData, back string) []Button {
	n := c.Neighbors
	if n == nil || n.Total < 2 {
		return nil
	}
	prev := Button{Text: i18n.T(lang, "diary.btn_prev"), Data: actNop}
	if n.PrevTitleId != nil {
		prev = btn(i18n.T(lang, "diary.btn_prev"), actTitle, strconv.FormatInt(*n.PrevTitleId, 10), back)
	}
	next := Button{Text: i18n.T(lang, "diary.btn_next"), Data: actNop}
	if n.NextTitleId != nil {
		next = btn(i18n.T(lang, "diary.btn_next"), actTitle, strconv.FormatInt(*n.NextTitleId, 10), back)
	}
	pos := Button{Text: fmt.Sprintf("%d / %d", n.Index, n.Total), Data: actNop}
	return []Button{prev, pos, next}
}

// appendFranchise добавляет кнопку «Франшиза» (экран франшизы с отметками дневника), если у тайтла есть франшиза из нескольких тайтлов.
// Экран вернётся на эту карточку.
func appendFranchise(lang string, rows [][]Button, c cardData) [][]Button {
	if c.FranchiseID == nil || c.ID <= 0 {
		return rows
	}
	return append(rows, row(btn(i18n.T(lang, "diary.btn_franchise"), actFranchiseView, strconv.FormatInt(*c.FranchiseID, 10), backCard(c.ID))))
}

// backButton — кнопка «назад» по токену возврата.
func backButton(lang, back string) Button {
	return Button{Text: i18n.T(lang, "diary.btn_back"), Data: backCallback(back)}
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
	v := cardScreen(lang, c, i18n.T(lang, "diary.rating_pick"), nil, nil)
	v.Rows = append(ratingRows(lang, id, back, c.Rating != nil), row(btn(i18n.T(lang, "diary.btn_back"), actTitle, id, back)))
	return v
}

var statusOrder = []apiclient.Status{apiclient.Watching, apiclient.Planned, apiclient.Completed, apiclient.OnHold, apiclient.Dropped}

func statusView(lang string, c cardData, back string) View {
	id := strconv.FormatInt(c.ID, 10)
	v := cardScreen(lang, c, i18n.T(lang, "diary.status_pick"), nil, nil)
	for _, s := range statusOrder {
		b := btn(statusLabel(lang, s), actStatusSet, id, statusCode(string(s)), back)
		if s == c.Status {
			b.Style = stylePrimary // текущий статус выделен цветом кнопки, а не значком в тексте
		}
		v.Rows = append(v.Rows, row(b))
	}
	v.Rows = append(v.Rows, row(btn(i18n.T(lang, "diary.btn_back"), actTitle, id, back)))
	return v
}

func confirmView(lang, textKey string, c cardData, yesLabelKey, yesAction, back string) View {
	id := strconv.FormatInt(c.ID, 10)
	v := View{TitleID: c.ID, Text: spa.FitText(i18n.T(lang, textKey, "name", spa.Truncate(c.Name, 100)), maxCaption)}
	if c.Poster != nil {
		v.Poster = *c.Poster
	}
	yes := btn(i18n.T(lang, yesLabelKey), yesAction, id, back)
	yes.Style = styleDanger
	v.Rows = [][]Button{
		row(yes),
		row(btn(i18n.T(lang, "diary.btn_cancel"), actTitle, id, back)),
	}
	return v
}

// maxEpisode — наибольшая серия, которую можно отметить: известное число серий, а у идущего тайтла не больше вышедших (последнее проверяет API).
func maxEpisode(c cardData) int32 {
	if c.EpisodesTotal != nil && *c.EpisodesTotal > 0 && !(c.ReleaseStatus == "ongoing" && c.EpisodesAired > 0 && c.EpisodesAired < *c.EpisodesTotal) {
		return *c.EpisodesTotal
	}
	if c.EpisodesAired > 0 {
		return c.EpisodesAired
	}
	if c.EpisodesTotal != nil {
		return *c.EpisodesTotal
	}
	return 0
}

// episodePromptView — приглашение ввести номер серии; hint — почему прошлый ввод не принят.
func episodePromptView(lang string, c cardData, back, hint string) View {
	id := strconv.FormatInt(c.ID, 10)
	text := i18n.T(lang, "diary.episode_prompt", "max", maxEpisode(c))
	if hint != "" {
		text = hint + "\n\n" + text
	}
	v := View{TitleID: c.ID, Text: spa.FitText(text, maxCaption)}
	if c.Poster != nil {
		v.Poster = *c.Poster
	}
	v.Rows = [][]Button{row(btn(i18n.T(lang, "diary.btn_cancel"), actTitle, id, back))}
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
	return View{Text: i18n.T(lang, "diary.note_prompt", "name", spa.Truncate(c.Name, 100)), Rows: rows}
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
		title = statusLabel(lang, apiclient.Status(status))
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
	code := statusCode(status)
	if status == "" {
		code = "a"
	}
	back := backList(status, sort, pageNo)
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
	genreRows, sortRow := listFilters(lang, code, sort, ex)
	var rich strings.Builder
	for _, r := range genreRows {
		rich.WriteString(spa.RichButtons("center", r...))
	}
	if len(genreRows) > 0 {
		rich.WriteString(spa.RichDivider)
	}
	rich.WriteString(spa.RichButtons("center", sortRow...))
	if empty {
		rich.WriteString(spa.RichParagraph(i18n.T(lang, "diary.list_empty")))
	} else {
		rich.WriteString(spa.RichTable(rows...))
	}
	pager := pager3(lang, pageNo, hasNext, func(n int) string { return cbData(actList, code, sort, strconv.Itoa(n)) })
	if !empty || pageNo > 1 {
		rich.WriteString(spa.RichButtons("center", pager...))
	}
	v.Rich = rich.String()
	v.Inline = append(append([][]Button{}, genreRows...), sortRow)
	v.ClassicOnly = classic
	if !empty || pageNo > 1 {
		v.ClassicOnly = append(v.ClassicOnly, pager)
	}
	// Под сообщением остаются вкладки статусов и «Меню».
	v.Rows = append(v.Rows, tabsRow(lang, code, sort)...)
	v.Rows = append(v.Rows, toMenu(lang))
	return v
}

// listFilters — кнопки фильтров списка: ряды жанров по три («Все жанры (N)» первой, активный зелёный, в подписи число тайтлов) и ряд сортировки.
func listFilters(lang, code, sort string, ex listExtra) ([][]Button, []Button) {
	var genreRows [][]Button
	if ex.Facets != nil && len(ex.Facets.Genres) > 0 {
		all := btn(i18n.T(lang, "diary.genre_all", "count", ex.Facets.Total), actListGenre, "0")
		if ex.Genre == 0 {
			all.Style = styleSuccess
		}
		chips := []Button{all}
		for _, g := range ex.Facets.Genres {
			b := btn(fmt.Sprintf("%s (%d)", spa.Truncate(g.Name, 14), g.Count), actListGenre, strconv.FormatInt(g.Id, 10))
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
		chip := btn(i18n.T(lang, "diary.list_rating_chip", "rating", ex.Rating), actListRating, "0")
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
		row(backButton(lang, origin), btn(i18n.T(lang, "diary.btn_menu"), actMenu)),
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

// tabsRow — вкладки статусов; активная зелёная.
func tabsRow(lang, activeCode, sort string) [][]Button {
	codes := []string{"a", "w", "p", "c", "h", "d"}
	label := func(code string) string {
		name := i18n.T(lang, "diary.btn_all")
		if code != "a" {
			name = statusLabel(lang, apiclient.Status(statusCodes[code]))
		}
		return name
	}
	var rows [][]Button
	for i := 0; i < len(codes); i += 3 {
		var r []Button
		for _, code := range codes[i : i+3] {
			b := btn(label(code), actList, code, sort, "1")
			if code == activeCode {
				b.Style = styleSuccess
			}
			r = append(r, b)
		}
		rows = append(rows, r)
	}
	return rows
}

func simpleView(text string, rows ...[]Button) View {
	return View{Text: spa.FitText(text, maxText), Rows: rows}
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
func statsView(lang string, st *apiclient.Stats, section string) View {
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
	periodRow := chips(statsPeriods, period, func(code string) []string { return []string{code, section} })
	sectionRow := chips(statsSections, section, func(code string) []string { return []string{period, code} })

	var rich strings.Builder
	rich.WriteString(spa.RichParagraph(i18n.T(lang, titleKey)))
	rich.WriteString(spa.RichButtons("center", periodRow...))
	rich.WriteString(spa.RichButtons("center", sectionRow...))
	rich.WriteString(spa.RichDivider)
	if st.Total == 0 {
		rich.WriteString(spa.RichParagraph(i18n.T(lang, "diary.stats_empty")))
	} else {
		rich.WriteString(statsBody(lang, st, section))
	}
	v := View{Text: spa.FitText(statsText(lang, st, titleKey), maxText), Rich: rich.String()}
	v.Inline = [][]Button{periodRow, sectionRow}
	v.Rows = [][]Button{toMenu(lang)}
	return v
}

func statsBody(lang string, st *apiclient.Stats, section string) string {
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
				b := btn(strconv.Itoa(i+1), actStatsDrill, "r", strconv.Itoa(i+1))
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
			b := btn(spa.Truncate(g.Name, 24), actStatsDrill, "g", strconv.FormatInt(g.Id, 10))
			rows = append(rows, []spa.RichCell{buttonCell(b), textCell(statsBar(g.Count, max, 8) + " " + strconv.FormatInt(g.Count, 10))})
		}
		if len(rows) == 0 {
			return spa.RichParagraph(i18n.T(lang, "diary.stats_no_genres"))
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
		return two(rows...) + spa.RichParagraph(i18n.T(lang, "diary.stats_dyn_note"))
	}
	// обзор: сводка и статусы с переходом в список
	rows := [][]spa.RichCell{
		label(i18n.T(lang, "diary.stats_l_titles"), strconv.FormatInt(st.Total, 10)),
		label(i18n.T(lang, "diary.stats_l_episodes"), strconv.FormatInt(st.Episodes, 10)),
		label(i18n.T(lang, "diary.stats_l_time"), "≈ "+humanTime(lang, st.Minutes)),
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
			b := btn(statusLabel(lang, s), actStatsDrill, "s", statusCode(string(s)))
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
func statsText(lang string, st *apiclient.Stats, titleKey string) string {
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

// settingsView — флаги модуля и ссылка на общие настройки в боте-хабе. Кнопки несут целевое значение флага.
func settingsView(lang string, st *apiclient.DiarySettings, hubURL string, sources []apiclient.SourceInfo) View {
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
	mainKey := "diary.btn_main_set_on"
	if st.MainStoryOnly {
		mainKey = "diary.btn_main_set_off"
	}
	groupKey := "diary.btn_group_on"
	if st.GroupFranchises {
		groupKey = "diary.btn_group_off"
	}
	preferred := i18n.T(lang, "diary.pref_default")
	if st.PreferredSource != nil && *st.PreferredSource != "" {
		preferred = sourceName(sources, *st.PreferredSource)
	}
	lines := []string{
		i18n.T(lang, "diary.settings_title"), "",
		i18n.T(lang, "diary.settings_public", "state", state(st.ListPublic)),
		i18n.T(lang, "diary.settings_notify", "state", state(st.NotifyNewEpisodes)),
		i18n.T(lang, "diary.settings_group", "state", state(st.GroupFranchises)),
		i18n.T(lang, "diary.settings_main", "state", state(st.MainStoryOnly)),
	}
	if len(sources) > 1 {
		lines = append(lines, i18n.T(lang, "diary.settings_source", "source", preferred))
	}
	text := strings.Join(append(lines, "", i18n.T(lang, "diary.settings_note"), i18n.T(lang, "diary.settings_general")), "\n")
	rows := [][]Button{
		row(btn(i18n.T(lang, pubKey), actSetFlag, "p", b2i(!st.ListPublic))),
		row(btn(i18n.T(lang, notifyKey), actSetFlag, "n", b2i(!st.NotifyNewEpisodes))),
		row(btn(i18n.T(lang, groupKey), actSetFlag, "g", b2i(!st.GroupFranchises))),
		row(btn(i18n.T(lang, mainKey), actSetFlag, "m", b2i(!st.MainStoryOnly))),
	}
	if len(sources) > 1 {
		// выбор источника данных: активный подсвечен цветом, «по умолчанию» возвращает общий приоритет каталога
		var picks []Button
		def := btn(i18n.T(lang, "diary.pref_default"), actPrefSource, "-")
		if st.PreferredSource == nil || *st.PreferredSource == "" {
			def.Style = stylePrimary
		}
		picks = append(picks, def)
		for _, src := range sources {
			b := btn(src.Name, actPrefSource, src.Code)
			if st.PreferredSource != nil && *st.PreferredSource == src.Code {
				b.Style = stylePrimary
			}
			picks = append(picks, b)
		}
		rows = append(rows, picks)
	}
	if hubURL != "" {
		rows = append(rows, row(Button{Text: i18n.T(lang, "diary.btn_hub_settings"), URL: hubURL}))
	}
	rows = append(rows, toMenu(lang))
	return View{Text: spa.FitText(text, maxText), Rows: rows}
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
	nick := spa.Truncate(j.Username, 40)
	if j.Status == "failed" {
		key := "diary.import_err_" + derefStr(j.Error)
		text := i18n.T(lang, key, "nick", nick)
		if text == key {
			text = i18n.T(lang, "diary.import_err_generic")
		}
		return View{Text: spa.FitText(text, maxText), Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_retry_import"), actImportSrc)), toMenu(lang)}}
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
	return View{Text: spa.FitText(strings.Join(lines, "\n"), maxText), Rows: rows}
}

func derefStr(s *string) string {
	if s == nil {
		return ""
	}
	return *s
}

// sourcePickView — выбор источника данных из карточки: активный подсвечен, «По умолчанию» возвращает общий приоритет каталога.
// Выбор общий для всех тайтлов; данные источника подставляются у тех тайтлов, у которых они есть. «Назад» — на карточку.
func sourcePickView(lang string, sources []apiclient.SourceInfo, preferred *string, titleID int64, back string) View {
	id := strconv.FormatInt(titleID, 10)
	none := preferred == nil || *preferred == ""
	def := btn(i18n.T(lang, "diary.pref_default"), actSourceSet, "-", id, back)
	if none {
		def.Style = stylePrimary
	}
	picks := []Button{def}
	for _, src := range sources {
		b := btn(src.Name, actSourceSet, src.Code, id, back)
		if !none && *preferred == src.Code {
			b.Style = stylePrimary
		}
		picks = append(picks, b)
	}
	text := i18n.T(lang, "diary.pick_source_title") + "\n\n" + i18n.T(lang, "diary.pick_source_note")
	return View{
		Text: spa.FitText(text, maxText),
		Rows: [][]Button{picks, row(btn(i18n.T(lang, "diary.btn_back"), actTitle, id, back), btn(i18n.T(lang, "diary.btn_menu"), actMenu))},
	}
}
