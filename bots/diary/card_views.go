package main

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// cardData — всё, что нужно нарисовать карточку; собирается и из карточки каталога, и из ответа дневника.
type cardData struct {
	ID            int64
	AppURL        string // страница тайтла в миниаппе; пусто — миниапп не включён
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
	// Chapters — у манги есть уведомления о новых главах (источник глав включён в API).
	Chapters bool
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
	// Link — ссылка для просмотра записи (nil — не задана); LinkKnown — API на неё ответил (иначе кнопки ссылки нет вовсе: состояние неизвестно).
	// LinkRow — готовый ряд «ссылка · Изм.» (собирает cardView).
	Link      *apiclient.WatchLink
	LinkKnown bool
	LinkRow   []Button

	// Media — раздел: у манги EpisodesTotal и Progress — главы, рядом тома.
	Media        apiclient.MediaType
	VolumesTotal *int32
	Volumes      int32

	// Source — манга, по которой снято аниме, и до какой главы оно дошло (nil — не знаем или это манга).
	Source *apiclient.AnimeSource
	// Invite — маскот зовёт в эту мангу сразу после последней серии (nil — не зовёт).
	Invite *apiclient.MangaInvite
	// Known — сколько первых глав манги знакомы только по аниме и прочитанными не считаются.
	Known int32

	InDiary  bool
	Status   apiclient.Status
	Progress int32
	Rating   *int32
	Note     *string
	// AdvisedBy — маскот, по чьему совету тайтл попал в дневник (пусто — сам).
	AdvisedBy string
}

func sourceNames(src []apiclient.TitleSource) []string {
	out := make([]string, 0, len(src))
	for _, s := range src {
		out = append(out, s.Name)
	}
	return out
}

// withManga дополняет карточку главами и томами; у аниме ничего не меняет.
func (c *cardData) withManga(m *apiclient.MangaBrief, volumes *int32) {
	c.Media = mediaOf(m)
	if m == nil {
		return
	}
	c.EpisodesTotal, c.VolumesTotal, c.EpisodesAired = m.ChaptersTotal, m.VolumesTotal, 0
	if volumes != nil {
		c.Volumes = *volumes
	}
}

// finished — тайтл закончился, и число глав и томов окончательное: у выходящей манги источник отстаёт, поэтому потолка нет (так же считает API).
func (c cardData) finished() bool {
	return c.ReleaseStatus == "released" || c.ReleaseStatus == "discontinued"
}

func cardFromTitle(c *apiclient.TitleCard) cardData {
	t := c.Title
	d := cardData{ID: t.Id, Name: t.Name, NameOrig: t.NameOrig, Kind: t.Kind, Year: t.Year, EpisodesTotal: t.EpisodesTotal,
		EpisodesAired: t.EpisodesAired, ReleaseStatus: t.ReleaseStatus, Score: t.Score, Poster: t.PosterUrl,
		DubAvailable: c.DubSubscriptionAvailable, DubSubscribed: c.DubSubscribed, Sources: sourceNames(t.Sources), FranchiseID: t.FranchiseId, Source: bookOf(t.AdaptedFrom), Invite: c.Invite}
	if e := c.Entry; e != nil {
		d.InDiary, d.Status, d.Progress, d.Rating, d.Note = true, e.Status, e.Progress, e.Rating, e.Note
		d.AdvisedBy, d.Known = adviser(e.AdvisedBy), count(e.KnownChapters)
		d.withManga(t.Manga, e.ProgressVolumes)
		return d
	}
	d.withManga(t.Manga, nil)
	return d
}

// adviser — ключ маскота-советчика записи; пусто — тайтл нашёлся без маскотов.
func adviser(m *apiclient.Mascot) string {
	if m == nil {
		return ""
	}
	return string(*m)
}

func cardFromEntry(e *apiclient.Entry) cardData {
	t := e.Title
	d := cardData{ID: t.Id, Name: t.Name, NameOrig: t.NameOrig, Kind: t.Kind, Year: t.Year, EpisodesTotal: t.EpisodesTotal,
		EpisodesAired: t.EpisodesAired, ReleaseStatus: t.ReleaseStatus, Score: t.Score, Poster: t.PosterUrl,
		InDiary: true, Status: e.Status, Progress: e.Progress, Rating: e.Rating, Note: e.Note, AdvisedBy: adviser(e.AdvisedBy), Sources: sourceNames(t.Sources), FranchiseID: t.FranchiseId, Known: count(e.KnownChapters)}
	d.withManga(t.Manga, e.ProgressVolumes)
	return d
}

func episodesLine(lang string, c cardData) string {
	if c.Media == manga {
		var parts []string
		if c.EpisodesTotal != nil && *c.EpisodesTotal > 0 {
			parts = append(parts, i18n.T(lang, "diary.card_chapters", "total", *c.EpisodesTotal))
		}
		if c.VolumesTotal != nil && *c.VolumesTotal > 0 {
			parts = append(parts, i18n.T(lang, "diary.card_volumes", "total", *c.VolumesTotal))
		}
		return strings.Join(parts, " · ")
	}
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
	// Say — слова маскота над карточкой.
	Say string
}

// cardView — карточка тайтла с кнопками. Для тайтла не из дневника — кнопки добавления.
func cardView(lang string, c cardData, back string, o cardOpts) View {
	id := strconv.FormatInt(c.ID, 10)
	if c.ID > 0 && c.SourceName == "" && c.Media != manga && !(o.JustCompleted && c.InDiary) {
		// у тайтла каталога источник данных можно сменить (личный приоритет источника): карандаш у подписи источников
		c.SourceEdit = &Button{Text: i18n.T(lang, "diary.btn_edit"), Data: cbData(actSourcePick, id, back)}
	}
	head := o.Say
	var inline [][]Button // один ряд из пяти кнопок: в rich встроен в карточку, без rich — первый ряд клавиатуры
	if o.JustCompleted && c.InDiary {
		head = words(lang, c.Media, "diary.completed")
	} else if c.InDiary && !c.announced() { // у анонса серий нет: ни шкалы прогресса, ни кнопок серий
		inline = append(inline, episodeRow(lang, c, id, back))
		if c.Media == manga {
			inline = append(inline, volumeRow(lang, c, id, back))
		}
	}
	if c.InDiary && !o.JustCompleted {
		c.LinkRow = linkRow(lang, c, id, back)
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
	if o.JustCompleted && c.InDiary {
		v.Rows = ratingRows(lang, id, back, c.Rating != nil)
		if c.Invite != nil {
			v.Rows = append(appendBook(lang, nil, c, back), v.Rows...)
		} else {
			v.Rows = appendBook(lang, v.Rows, c, back)
		}
		v.Rows = append(v.Rows, row(btn(i18n.T(lang, "diary.rating_skip"), actTitle, id, back)))
		return v
	}
	if c.SourceEdit != nil {
		// без Rich: тот же выбор источника обычной кнопкой (в Rich — карандаш в подписи источников)
		v.ClassicOnly = append(v.ClassicOnly, row(btn(i18n.T(lang, "diary.btn_source"), actSourcePick, id, back)))
	}
	if !c.InDiary {
		v.Rows = [][]Button{
			row(btn(i18n.T(lang, "diary.btn_add_planned"), actAdd, id, "p", back), btn(words(lang, c.Media, "diary.btn_add_watching"), actAdd, id, "w", back)),
		}
		v.Rows = appendNotify(lang, v.Rows, c, id, back)
		v.Rows = appendDub(lang, v.Rows, c, id, back)
		v.Rows = appendFranchise(lang, v.Rows, c)
		v.Rows = appendBook(lang, v.Rows, c, back)
		v.Rows = appendShare(lang, v.Rows, c, id, back)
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
	if len(c.LinkRow) > 0 {
		classic = append([][]Button{c.LinkRow}, classic...) // без rich ссылка стоит сразу под рядом серий, как в таблице
	}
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
	if c.LinkKnown && c.Link == nil {
		add = append(add, btn(i18n.T(lang, "diary.btn_link_add"), actLinkAsk, id, back))
	}
	if len(add) > 0 {
		v.Rows = append(v.Rows, add)
	}
	v.Rows = appendNotify(lang, v.Rows, c, id, back)
	v.Rows = appendDub(lang, v.Rows, c, id, back)
	v.Rows = appendKnown(lang, v.Rows, c, id, back)
	v.Rows = appendFranchise(lang, v.Rows, c)
	v.Rows = appendBook(lang, v.Rows, c, back)
	v.Rows = appendShare(lang, v.Rows, c, id, back)
	v.Rows = append(v.Rows, row(remove))
	return v
}

// announced — тайтл ещё не вышел (анонс): прогресс просмотра у него не показываем и не двигаем.
func (c cardData) announced() bool { return c.ReleaseStatus == "anons" }

// episodeRow — управление просмотром одним рядом из пяти кнопок: «С нуля · −1 · Серия · +1 · Просмотрено». Крайние зеркальны: «С нуля» и «Просмотрено»
// переводят запись в начало и в конец, «−1» и «+1» двигают на серию, «Серия» просит ввести номер. Кнопки, которым сейчас некуда вести (в начале нет «−1»
// и «С нуля», в конце — «+1», у просмотренного — «Просмотрено»), остаются на месте и ничего не делают (`nop`): ряд не прыгает.
func episodeRow(lang string, c cardData, id, back string) []Button {
	inert := func(key string) Button { return Button{Text: words(lang, c.Media, key), Data: actNop} }
	fromStart, minus, plus, watched := inert("diary.btn_from_start"), inert("diary.btn_minus_one"), inert("diary.btn_plus_one"), inert("diary.btn_watched")
	if c.Progress > 0 {
		fromStart = btn(i18n.T(lang, "diary.btn_from_start"), actResetAsk, id, back) // с подтверждением: прогресс и даты пропадут
		minus = btn(i18n.T(lang, "diary.btn_minus_one"), actProgress, id, strconv.Itoa(int(c.Progress-1)), back)
	}
	if next, ok := nextEpisode(c); ok {
		plus = btn(i18n.T(lang, "diary.btn_plus_one"), actProgress, id, strconv.Itoa(int(next)), back)
	}
	if c.Status != apiclient.Completed {
		watched = btn(words(lang, c.Media, "diary.btn_watched"), actStatusSet, id, "c", back) // прогресс на максимум решает API
	}
	episode := btn(words(lang, c.Media, "diary.btn_episode"), actEpisodeAsk, id, back)
	return []Button{fromStart, minus, episode, plus, watched}
}

// volumeRow — тома манги: «−1 том · Том · +1 том». Том отмечают рядом с главой по желанию, поэтому ряд короче и без «С нуля» и «Прочитано».
func volumeRow(lang string, c cardData, id, back string) []Button {
	minus := Button{Text: i18n.T(lang, "diary.btn_minus_volume"), Data: actNop}
	plus := Button{Text: i18n.T(lang, "diary.btn_plus_volume"), Data: actNop}
	if c.Volumes > 0 {
		minus.Data = cbData(actVolume, id, strconv.Itoa(int(c.Volumes-1)), back)
	}
	if last := c.VolumesTotal; !c.finished() || last == nil || *last <= 0 || c.Volumes < *last {
		plus.Data = cbData(actVolume, id, strconv.Itoa(int(c.Volumes+1)), back)
	}
	return []Button{minus, btn(i18n.T(lang, "diary.btn_volume"), actVolumeAsk, id, back), plus}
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
	// номер записи раскрывает клавиатуру номеров: переход сразу на нужную запись франшизы
	pos := Button{Text: fmt.Sprintf("%d / %d", n.Index, n.Total), Data: actNop}
	if len(n.TitleIds) == int(n.Total) {
		pos.Data = cbData(actCardPages, strconv.FormatInt(c.ID, 10), back, strconv.Itoa(blockOf(int(n.Index))))
	}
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

// nextEpisode — целевой прогресс для «+1»: текущий + 1 (а не «прибавь»). Кнопки нет, когда известное число серий
// уже достигнуто; тонкости (вышла ли серия) решает API, бот лишь показывает его ответ.
func nextEpisode(c cardData) (int32, bool) {
	next := c.Progress + 1
	if c.EpisodesTotal != nil && *c.EpisodesTotal > 0 && next > *c.EpisodesTotal && (c.Media != manga || c.finished()) {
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
	v.Rows = ratingRows(lang, id, back, c.Rating != nil)
	return v
}

var statusOrder = []apiclient.Status{apiclient.Watching, apiclient.Planned, apiclient.Completed, apiclient.OnHold, apiclient.Dropped}

func statusView(lang string, c cardData, back string) View {
	id := strconv.FormatInt(c.ID, 10)
	v := cardScreen(lang, c, i18n.T(lang, "diary.status_pick"), nil, nil)
	for _, s := range statusOrder {
		b := btn(statusIn(lang, c.Media, s), actStatusSet, id, statusCode(string(s)), back)
		if s == c.Status {
			b.Style = stylePrimary // текущий статус выделен цветом кнопки, а не значком в тексте
		}
		v.Rows = append(v.Rows, row(b))
	}
	return v
}

func confirmView(lang, textKey string, c cardData, yesLabelKey, yesAction, back string) View {
	id := strconv.FormatInt(c.ID, 10)
	v := View{TitleID: c.ID, Text: spa.FitText(words(lang, c.Media, textKey, "name", spa.Truncate(c.Name, 100)), maxCaption)}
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
	return numberPromptView(lang, c, back, hint, "diary.episode_prompt", maxEpisode(c))
}

// volumePromptView — то же для номера тома манги.
func volumePromptView(lang string, c cardData, back, hint string) View {
	last := int32(0)
	if c.VolumesTotal != nil {
		last = *c.VolumesTotal
	}
	return numberPromptView(lang, c, back, hint, "diary.volume_prompt", last)
}

// numberPromptView — приглашение ввести число; last — наибольшее допустимое. У манги, пока она выходит, оно неизвестно: предела в тексте нет.
func numberPromptView(lang string, c cardData, back, hint, key string, last int32) View {
	id := strconv.FormatInt(c.ID, 10)
	if c.Media == manga && (last <= 0 || !c.finished()) {
		key += "_open"
	}
	text := words(lang, c.Media, key, "max", last)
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

// sourcePickView — выбор источника данных из карточки: активный подсвечен, «По умолчанию» возвращает общий приоритет каталога.
// Выбор действует только для этого тайтла (общий выбор — в настройках); «Назад» ведёт на карточку.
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
		Rows: [][]Button{picks},
	}
}

// franchiseSourceAskView — после выбора источника для тайтла: перепривязать ли всю франшизу к нему. Применяет только явное «Да».
func franchiseSourceAskView(lang, sourceName string, offer *apiclient.FranchiseOffer, code string, titleID int64, back string) View {
	id := strconv.FormatInt(titleID, 10)
	yes := btn(i18n.T(lang, "diary.btn_franchise_source_yes"), actFranchiseSource, strconv.FormatInt(offer.Id, 10), code, id, back)
	yes.Style = stylePrimary
	return View{
		Text: i18n.T(lang, "diary.franchise_source_ask", "source", sourceName, "titles", titlesOf(lang, offer.Titles)),
		Rows: [][]Button{row(yes), row(btn(i18n.T(lang, "diary.btn_franchise_source_no"), actTitle, id, back))},
	}
}

// titlesOf — «у 1 тайтла», «у 3 тайтлов»: количество тайтлов в родительном падеже.
func titlesOf(lang string, n int64) string {
	return counted(lang, int(n), [3]string{"тайтла", "тайтлов", "тайтлов"}, [2]string{"title", "titles"})
}

// cardGridView — карточка с развёрткой номеров записей франшизы вместо обычных кнопок: номера идут по gridRowButtons в ряду (см. [pageGrid]),
// выбранный открывает карточку своей записи, а текущая выделена. Без списка записей от API (старый ответ) возвращается обычная карточка.
func cardGridView(lang string, c cardData, back string, o cardOpts, block int) View {
	v := cardView(lang, c, back, o)
	n := c.Neighbors
	if n == nil || n.Total < 2 || len(n.TitleIds) != int(n.Total) {
		return v
	}
	id := strconv.FormatInt(c.ID, 10)
	page := func(i int) string { return cbData(actTitle, strconv.FormatInt(n.TitleIds[i-1], 10), back) }
	more := func(b int) string { return cbData(actCardPages, id, back, strconv.Itoa(b)) }
	// в клавиатуре только номера: действия записи и встроенные кнопки (в обычном виде они тоже клавиатура) скрыты, чтобы вместе с рядом
	// навигации она не выходила за лимиты Telegram
	v.Rows = pageGrid(lang, int(n.Total), int(n.Index), block, page, more)
	v.ClassicOnly, v.Inline = nil, nil
	return v
}
