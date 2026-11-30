package main

// Отображение поиска по источникам: единственное место, где решается раскладка экрана; логика (состояние, API, callback_data) от неё не зависит.
// Раскладка (Rich Message): таблица — в шапке запрос, в каждой строке кнопка результата (или франшизы); под таблицей страницы «◀ N ▶»
// (всегда три кнопки); затем разделитель и кнопки внутри сообщения — источники и режим «по тайтлам / по франшизам». Эти кнопки остаются
// и на экране ожидания. Без Rich Messages то же самое идёт обычной клавиатурой (Inline, ClassicOnly, Rows).
//
// Контракт данных слоя: на вход [searchScreen], на выход [View]. Чистая функция: ничего не читает и не отправляет.
// Поля, приходящие от API для каждого результата: source, external_id, display_name, names[], kind, year, episodes_total, age_rating,
// image_url, title_id, in_diary, can_add, can_add_reason, group_key; для страницы: status (ok, empty, unavailable, rate_limited),
// retryable, retry_after_secs, has_more, cached, attribution. Состояния экрана: результаты, пусто, источник недоступен, лимит,
// истёкший запрос ([searchExpiredView]), «уже в дневнике» (InDiary), «нельзя добавить» (CanAdd/CanAddReason), требование атрибуции.
// По указаниям владельца: активный источник и режим — цветом (primary); тайтл в дневнике — зелёным (success); строки «Результаты поиска» нет.

import (
	"hash/fnv"
	"strconv"
	"strings"
	"unicode/utf8"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// Режимы выдачи: по тайтлам (каждая строка таблицы — тайтл) и по франшизам (строка — франшиза, внутри — её состав).
const (
	modeTitles     = "t"
	modeFranchises = "f"
)

// searchScreen — всё, что нужно экрану результатов поиска по источнику.
type searchScreen struct {
	Lang    string
	Query   string
	SID     string
	Sources []apiclient.SourceInfo
	Active  string // код активного источника
	Mode    string // modeTitles или modeFranchises (действует, только если источник отдаёт франшизы)
	Page    int
	Result  *apiclient.SourceSearchPage // nil: результатов ещё нет (идёт запрос или экран ожидания)
	Waiting bool                        // экран ожидания: в таблице «Ищу…», кнопки источников и режима остаются на месте
}

func sourceName(sources []apiclient.SourceInfo, code string) string {
	for _, s := range sources {
		if s.Code == code {
			return s.Name
		}
	}
	return code
}

// supportsFranchises — отдаёт ли источник франшизы (по заявленным возможностям из списка источников).
func supportsFranchises(sources []apiclient.SourceInfo, code string) bool {
	for _, s := range sources {
		if s.Code == code {
			return s.Capabilities.Franchises
		}
	}
	return false
}

// effectiveMode — режим выдачи с учётом возможностей источника: без франшиз у источника всегда «по тайтлам».
func effectiveMode(sources []apiclient.SourceInfo, code, mode string) string {
	if mode == modeFranchises && supportsFranchises(sources, code) {
		return modeFranchises
	}
	return modeTitles
}

// sourceButtons — ряд источников; активный выделен цветом. Для одного источника выбирать не из чего, ряда нет.
func sourceButtons(sc searchScreen) []Button {
	if len(sc.Sources) < 2 {
		return nil
	}
	out := make([]Button, 0, len(sc.Sources))
	for _, s := range sc.Sources {
		b := Button{Text: s.Name, Data: cbData(actSourceSw, sc.SID, s.Code)}
		if s.Code == sc.Active {
			b.Style = stylePrimary
		}
		out = append(out, b)
	}
	return out
}

// modeButtons — выбор «по франшизам / по тайтлам»; активный выделен цветом. Ряда нет, если источник франшиз не отдаёт.
func modeButtons(sc searchScreen) []Button {
	if !supportsFranchises(sc.Sources, sc.Active) {
		return nil
	}
	mk := func(key, label string) Button {
		b := Button{Text: i18n.T(sc.Lang, label), Data: cbData(actSearchMode, sc.SID, key)}
		if effectiveMode(sc.Sources, sc.Active, sc.Mode) == key {
			b.Style = stylePrimary
		}
		return b
	}
	return []Button{mk(modeTitles, "diary.mode_titles"), mk(modeFranchises, "diary.mode_franchises")}
}

// lineMax — сколько символов помещается в кнопку-ячейку таблицы результатов, не обрезаясь самим Telegram (с запасом: ширина зависит от шрифта).
const lineMax = 48

// minNameRunes — меньше этого названию не оставляем места, даже если суффикс длинный (суффикс тогда сокращается).
const minNameRunes = 24

// fitLine — подпись кнопки: название и дополнительные части («ТВ-сериал», «2013»). Длинное название сокращается из середины, чтобы конец,
// которым различаются сезоны и части, остался виден; суффикс в приоритете, пока название не стало короче minNameRunes.
func fitLine(name string, extra ...string) string {
	suffix := strings.Join(extra, " · ")
	if suffix != "" {
		suffix = " · " + suffix
	}
	room := lineMax - utf8.RuneCountInString(suffix)
	if room < minNameRunes {
		room = minNameRunes
		suffix = spa.Truncate(suffix, lineMax-room)
	}
	return spa.TruncateMiddle(name, room) + suffix
}

// distinctLabels — одинаковые подписи в одной таблице различаются номером: «Название (2)». Кнопки с неразличимым текстом не помогают выбрать.
func distinctLabels(bs []Button) {
	seen := map[string]int{}
	for i := range bs {
		seen[bs[i].Text]++
		if n := seen[bs[i].Text]; n > 1 {
			bs[i].Text += " (" + strconv.Itoa(n) + ")"
		}
	}
}

// hitLine — подпись кнопки результата: данные те же, что и в локальном поиске (название для показа, вид, год).
func hitLine(lang string, h apiclient.SourceHit) string {
	var extra []string
	if k := kindLabel(lang, h.Kind); k != "" {
		extra = append(extra, k)
	}
	if h.Year != nil {
		extra = append(extra, strconv.Itoa(int(*h.Year)))
	}
	return fitLine(h.DisplayName, extra...)
}

// hitButton — кнопка результата. Тайтл уже в каталоге открывает обычную карточку, остальные — карточку источника.
func hitButton(lang string, h apiclient.SourceHit, back string) Button {
	var b Button
	if h.TitleId != nil {
		b = btn(hitLine(lang, h), actTitle, strconv.FormatInt(*h.TitleId, 10), back)
	} else {
		b = btn(hitLine(lang, h), actSourceItem, h.Source, h.ExternalId, back)
	}
	if h.InDiary != nil {
		b.Style = styleSuccess
	}
	return b
}

// groupButton — кнопка франшизы в режиме «по франшизам». Франшиза открывает свой состав; тайтл без франшизы — как обычный результат.
// Если источник не говорит о франшизе в результатах поиска (Lookup, AniLiberty), открывается состав по запросу: у тайтла без франшизы
// вместо пустого состава откроется его карточка (см. showFranchise).
// Зелёным выделена группа, все тайтлы которой (из показанных) уже в дневнике.
func groupButton(lang string, g apiclient.FranchiseGroup, searchPage int) Button {
	var b Button
	switch {
	case g.GroupKey != nil || g.Lookup:
		name := spa.TruncateMiddle(g.Name, nameMaxWide)
		if g.GroupKey != nil {
			// подпись «· франшиза» — часть кнопки: название сокращается так, чтобы она поместилась
			tag := i18n.T(lang, "diary.franchise_group", "name", "")
			name = i18n.T(lang, "diary.franchise_group", "name", spa.TruncateMiddle(g.Name, nameMaxWide-utf8.RuneCountInString(tag)))
		}
		b = btn(name, actFranchiseCard, g.Source, g.ExternalId, strconv.Itoa(searchPage))
	case g.TitleId != nil:
		b = btn(spa.TruncateMiddle(g.Name, nameMaxWide), actTitle, strconv.FormatInt(*g.TitleId, 10), backSearch(searchPage))
	default:
		b = btn(spa.TruncateMiddle(g.Name, nameMaxWide), actSourceItem, g.Source, g.ExternalId, backSearch(searchPage))
	}
	if g.InDiary > 0 && g.InDiary >= g.Titles {
		b.Style = styleSuccess
	}
	return b
}

func attributionText(a *apiclient.Attribution) string {
	if a == nil || a.Text == nil {
		return ""
	}
	return strings.TrimSpace(*a.Text)
}

// pager3 — страницы под таблицей: всегда три кнопки «◀ N ▶». Стрелка, в сторону которой идти некуда, заменяется квадратом «■» (текстовый символ) и ничего не делает
// (`nop`): ряд не прыгает между экранами и не меняет число кнопок. Номер в середине — повторный показ этой же страницы.
func pager3(lang string, page int, hasNext bool, data func(int) string) []Button {
	prev := Button{Text: "■", Data: actNop}
	if page > 1 {
		prev = Button{Text: "◀", Data: data(page - 1)}
	}
	next := Button{Text: "■", Data: actNop}
	if hasNext {
		next = Button{Text: "▶", Data: data(page + 1)}
	}
	return []Button{prev, {Text: strconv.Itoa(page), Data: data(page)}, next}
}

// resultsTable — таблица результатов: в шапке запрос (как заголовок таблицы заметки), в каждой строке одна ячейка — кнопка или текст.
func resultsTable(head string, cells []spa.RichCell) string {
	rows := [][]spa.RichCell{{{Text: head, Header: true}}}
	for _, c := range cells {
		rows = append(rows, []spa.RichCell{c})
	}
	return spa.RichTable(rows...)
}

// Предельная длина названия на кнопке в ячейке Rich-таблицы. Telegram не переносит кнопку на вторую строку, а режет её сам с многоточием в конце
// (на скриншоте владельца кнопка в таблице из одной колонки обрезалась на 56–57 знаках): поэтому длинное название сокращаем сами из середины,
// чтобы остался виден конец (сезон, часть). Ширина зависит от клиента, значения взяты с запасом; подгоняются здесь.
const (
	nameMaxWide      = 52 // таблица из одной колонки: франшизы, строки-сообщения
	nameMaxColumn    = 36 // таблица «Название / Тип / Год»: названию остаётся колонка рядом с типом и годом
	nameMaxFranchise = 30 // экран франшизы «Название / Год / Статус»: статус занимает много места
)

// titleRow — строка таблицы результатов: кнопка с названием (в Rich), тип и год текстом в своих колонках и обычная кнопка для клавиатуры без Rich.
type titleRow struct {
	Name    Button
	Kind    string
	Year    string
	Classic Button
}

func yearText(y *int32) string {
	if y == nil {
		return "—"
	}
	return strconv.Itoa(int(*y))
}

// hitRow — строка результата поиска: название полностью, «ТВ» и год отдельно; в клавиатуре без Rich — прежняя подпись «название · вид · год».
func hitRow(lang string, h apiclient.SourceHit, back string) titleRow {
	classic := hitButton(lang, h, back)
	name := classic
	name.Text = spa.TruncateMiddle(h.DisplayName, nameMaxColumn)
	return titleRow{Name: name, Kind: kindShort(lang, h.Kind), Year: yearText(h.Year), Classic: classic}
}

// distinctRows — одинаковые строки (название, тип, год) различаются номером: «Название (2)»; в разных колонках разные тайтлы и так видны.
func distinctRows(rows []titleRow) {
	seen := map[string]int{}
	for i := range rows {
		key := rows[i].Name.Text + "|" + rows[i].Kind + "|" + rows[i].Year
		seen[key]++
		if n := seen[key]; n > 1 {
			suffix := " (" + strconv.Itoa(n) + ")"
			rows[i].Name.Text += suffix
			rows[i].Classic.Text += suffix
		}
	}
}

func classicRows(rows []titleRow) [][]Button {
	out := make([][]Button, 0, len(rows))
	for _, r := range rows {
		out = append(out, row(r.Classic))
	}
	return out
}

// titlesTable — таблица результатов из трёх колонок: первая строка — запрос (одна ячейка на всю ширину), вторая — шапка «Название / Тип / Год»,
// дальше по строке на тайтл: кнопка с названием, тип и год текстом.
func titlesTable(lang, head string, rows []titleRow) string {
	t := [][]spa.RichCell{
		{{Text: head, Colspan: 3, Bold: true}},
		{
			{Text: i18n.T(lang, "diary.col_name"), Header: true},
			{Text: i18n.T(lang, "diary.col_kind"), Header: true},
			{Text: i18n.T(lang, "diary.col_year"), Header: true},
		},
	}
	for _, r := range rows {
		t = append(t, []spa.RichCell{buttonCell(r.Name), textCell(r.Kind), textCell(r.Year)})
	}
	return spa.RichTable(t...)
}

// resultRows — кнопки результатов: одинаковые подписи различаются номером; ячейки таблицы для Rich и ряды клавиатуры без него.
func resultRows(bs []Button) ([]spa.RichCell, [][]Button) {
	distinctLabels(bs)
	cells := make([]spa.RichCell, 0, len(bs))
	rows := make([][]Button, 0, len(bs))
	for _, b := range bs {
		cells = append(cells, buttonCell(b))
		rows = append(rows, row(b))
	}
	return cells, rows
}

func buttonCell(b Button) spa.RichCell { return spa.RichCell{HTML: spa.RichInlineButton(b)} }

func textCell(t string) spa.RichCell { return spa.RichCell{Text: t} }

// bubbleButtons — кнопки в самом сообщении под таблицей: разделитель, затем источники и режим выдачи. Они остаются и на экране ожидания.
func bubbleButtons(rowsOf ...[]Button) string {
	var b strings.Builder
	for _, r := range rowsOf {
		b.WriteString(spa.RichButtons("center", r...))
	}
	if b.Len() == 0 {
		return ""
	}
	return spa.RichDivider + b.String()
}

func searchScreenView(sc searchScreen) View {
	name := sourceName(sc.Sources, sc.Active)
	res := sc.Result
	mode := effectiveMode(sc.Sources, sc.Active, sc.Mode)
	head := spa.Truncate(sc.Query, 60)

	var cells []spa.RichCell
	var classicResults [][]Button
	var table string   // таблица результатов в Rich; пусто — одноколоночная из cells (франшизы, сообщения)
	var message string // что вместо результатов: ожидание, пусто, сбой
	var pager []Button
	back := backSearch(sc.Page)
	switch {
	case sc.Waiting:
		message = i18n.T(sc.Lang, "diary.search_wait_short")
	case res == nil || res.Status == apiclient.Empty:
		message = i18n.T(sc.Lang, "diary.search_empty", "q", head)
	case res.Status == apiclient.Unavailable:
		message = i18n.T(sc.Lang, "diary.source_unavailable", "source", name)
	case res.Status == apiclient.RateLimited:
		secs := int64(10)
		if res.RetryAfterSecs != nil {
			secs = *res.RetryAfterSecs
		}
		message = i18n.T(sc.Lang, "diary.source_rate_limited", "source", name, "secs", secs)
	case mode == modeFranchises:
		var bs []Button
		for _, g := range res.Franchises {
			bs = append(bs, groupButton(sc.Lang, g, sc.Page))
		}
		cells, classicResults = resultRows(bs)
	default:
		var rows []titleRow
		for _, h := range res.Items {
			rows = append(rows, hitRow(sc.Lang, h, back))
		}
		distinctRows(rows)
		table, classicResults = titlesTable(sc.Lang, head, rows), classicRows(rows)
	}
	if message != "" {
		cells = []spa.RichCell{textCell(message)}
	}
	if table == "" {
		table = resultsTable(head, cells)
	}
	if res != nil && !sc.Waiting && res.Status == apiclient.Ok {
		pager = pager3(sc.Lang, sc.Page, res.HasMore, func(n int) string { return cbData(actSearchPg, sc.SID, strconv.Itoa(n)) })
	}

	attribution := ""
	if res != nil && !sc.Waiting {
		attribution = attributionText(res.Attribution)
	}
	srcs, modes := sourceButtons(sc), modeButtons(sc)

	text := head
	if message != "" {
		text += "\n\n" + message
	}
	if attribution != "" {
		text += "\n\n" + attribution
	}
	v := View{Text: spa.FitText(text, maxText)}
	var rich strings.Builder
	rich.WriteString(table)
	if len(pager) > 0 {
		rich.WriteString(spa.RichButtons("center", pager...))
	}
	if attribution != "" {
		rich.WriteString(spa.RichParagraph(attribution))
	}
	rich.WriteString(bubbleButtons(srcs, modes))
	v.Rich = rich.String()

	// Без Rich Messages: те же кнопки обычной клавиатурой — источники и режим, затем результаты и страницы.
	for _, r := range [][]Button{srcs, modes} {
		if len(r) > 0 {
			v.Inline = append(v.Inline, r)
		}
	}
	v.ClassicOnly = classicResults
	if len(pager) > 0 {
		v.ClassicOnly = append(v.ClassicOnly, pager)
	}

	if res != nil && !sc.Waiting {
		if (res.Status == apiclient.Unavailable || res.Status == apiclient.RateLimited) && res.Retryable {
			v.Rows = append(v.Rows, row(btn(i18n.T(sc.Lang, "diary.btn_retry"), actSearchPg, sc.SID, strconv.Itoa(sc.Page))))
		}
		if res.Attribution != nil && res.Attribution.Url != nil && res.Attribution.Text != nil && *res.Attribution.Url != "" {
			v.Rows = append(v.Rows, row(Button{Text: *res.Attribution.Text, URL: *res.Attribution.Url}))
		}
	}
	v.Rows = append(v.Rows, row(btn(i18n.T(sc.Lang, "diary.btn_search"), actSearchAsk), btn(i18n.T(sc.Lang, "diary.btn_menu"), actMenu)))
	return v
}

// franchiseScreen — состав франшизы: страница участников и откуда пришли (страница поиска, на которую вернёт «Назад»).
type franchiseScreen struct {
	Lang       string
	Source     string
	SourceName string
	ExternalID string
	Page       int // страница состава
	SearchPage int // страница поиска, с которой открыли
	Result     *apiclient.FranchisePage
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
	back := backFranchise(fs.Source, fs.ExternalID, fs.Page, fs.SearchPage)
	switch {
	case res == nil || res.Status == apiclient.Empty:
		message = i18n.T(fs.Lang, "diary.franchise_empty")
	case res.Status == apiclient.Unavailable:
		message = i18n.T(fs.Lang, "diary.source_unavailable", "source", fs.SourceName)
	case res.Status == apiclient.RateLimited:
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
		pager = pager3(fs.Lang, fs.Page, res.HasMore, func(n int) string {
			return cbData(actFranchise, fs.Source, fs.ExternalID, strconv.Itoa(n), strconv.Itoa(fs.SearchPage))
		})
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
	if len(pager) > 0 {
		rich += spa.RichButtons("center", pager...)
	}
	v.Rich = rich
	v.ClassicOnly = classic
	if len(pager) > 0 {
		v.ClassicOnly = append(v.ClassicOnly, pager)
	}
	if res != nil && (res.Status == apiclient.Unavailable || res.Status == apiclient.RateLimited) && res.Retryable {
		v.Rows = append(v.Rows, row(btn(i18n.T(fs.Lang, "diary.btn_retry"), actFranchise, fs.Source, fs.ExternalID, strconv.Itoa(fs.Page), strconv.Itoa(fs.SearchPage))))
	}
	// «Назад» из состава ведёт на карточку франшизы, откуда его открыли
	back2card := Button{Text: i18n.T(fs.Lang, "diary.btn_back"), Data: cbData(actFranchiseCard, fs.Source, fs.ExternalID, strconv.Itoa(fs.SearchPage))}
	v.Rows = append(v.Rows, row(back2card, btn(i18n.T(fs.Lang, "diary.btn_menu"), actMenu)))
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
		row(backButton(lang, backSearch(fs.SearchPage)), btn(i18n.T(lang, "diary.btn_menu"), actMenu)),
	}
	return v
}

// franchiseWaitView — «Ищу…» на время запроса состава франшизы; выйти назад можно и сейчас.
func franchiseWaitView(lang string, searchPage int) View {
	return View{
		Text: i18n.T(lang, "diary.search_wait_short"),
		Rows: [][]Button{row(backButton(lang, backSearch(searchPage)), btn(i18n.T(lang, "diary.btn_menu"), actMenu))},
	}
}

// searchExpiredView — состояние поиска истекло или экран устарел: просим повторить запрос.
func searchExpiredView(lang string) View {
	return View{
		Text: i18n.T(lang, "diary.search_stale"),
		Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_search"), actSearchAsk)), toMenu(lang)},
	}
}

// sourceCardKey — ключ кеша постера для карточки, у которой ещё нет id каталога: отрицательное число из источника и идентификатора,
// чтобы постеры разных результатов не путались между собой и с тайтлами каталога (их id положительные).
func sourceCardKey(source, externalID string) int64 {
	h := fnv.New64a()
	_, _ = h.Write([]byte(source + ":" + externalID))
	return -int64(h.Sum64()>>2) - 1
}

// sourceCardView — карточка результата поиска, которого нет в каталоге: данные источника и кнопки добавления.
// «Нельзя добавить» и требование атрибуции показываются строкой над таблицей (временно; оформление придёт от владельца).
func sourceCardView(lang string, c *apiclient.SourceCard, back string) View {
	orig := c.DisplayName
	for _, n := range c.Names {
		if n.Kind == "orig" {
			orig = n.Name
			break
		}
	}
	status := ""
	if c.ReleaseStatus != nil {
		status = *c.ReleaseStatus
	}
	data := cardData{
		Name: c.DisplayName, NameOrig: orig, Kind: c.Kind, Year: c.Year, EpisodesTotal: c.EpisodesTotal,
		ReleaseStatus: status, Score: c.Score, Poster: c.ImageUrl, SourceName: c.SourceName,
	}
	if c.EpisodesAired != nil {
		data.EpisodesAired = *c.EpisodesAired
	}
	var head []string
	if !c.CanAdd && c.CanAddReason != nil {
		head = append(head, i18n.T(lang, "diary.source_cannot_add_reason_"+*c.CanAddReason))
	}
	if a := attributionText(c.Attribution); a != "" {
		head = append(head, a)
	}
	v := cardScreen(lang, data, strings.Join(head, "\n"), nil, nil)
	v.TitleID = sourceCardKey(c.Source, c.ExternalId)
	if c.CanAdd {
		v.Rows = append(v.Rows, row(
			btn(i18n.T(lang, "diary.btn_add_planned"), actSourceAdd, c.Source, c.ExternalId, "p", back),
			btn(i18n.T(lang, "diary.btn_add_watching"), actSourceAdd, c.Source, c.ExternalId, "w", back),
		))
	}
	if c.Url != nil && *c.Url != "" {
		v.Rows = append(v.Rows, row(Button{Text: i18n.T(lang, "diary.source_link"), URL: *c.Url}))
	}
	v.Rows = append(v.Rows, row(backButton(lang, back)))
	return v
}
