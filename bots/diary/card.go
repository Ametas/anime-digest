package main

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// Карточка тайтла — таблица, под ней обычным текстом то, что относится к дневнику. Основной вид — настоящая таблица Telegram
// (Rich Message, [cardRich]). Запасной — моноширинная таблица в блоке кода MarkdownV2 ([cardTable]): к ней бот переходит, если
// Telegram не принял rich-сообщение или DIARY_RICH_MESSAGES=false. Ширина запасной таблицы — 36 знакомест: так она помещается
// в блок кода на экране телефона без переноса строк.
//
//	┌──────────────────────────────────┐
//	│ Название                         │
//	├──────────────────────────────────┤
//	│ Оригинальное название            │
//	├──────────┬──────┬────────────────┤
//	│ ТВ       │ 2020 │ 24 эп. · вышел │
//	├──────────┴──────┼────────────────┤
//	│ ★ 8.5           │ Shikimori      │
//	└─────────────────┴────────────────┘
var cardCols = []int{8, 4, 14}

const cardSource = "Shikimori" // откуда данные каталога

// releaseLabel — статус выхода; у результата поиска источник может его не сообщить, тогда прочерк (а не ключ перевода).
func releaseLabel(lang string, media apiclient.MediaType, status string) string {
	if status == "" {
		return "—"
	}
	return words(lang, media, "diary.rel_"+status)
}

// sourceLabel — подпись источника в таблице карточки: у карточки результата поиска свой источник, у остальных прежний.
func sourceLabel(c cardData) string {
	if c.SourceName != "" {
		return c.SourceName
	}
	if len(c.Sources) > 0 {
		return strings.Join(c.Sources, " · ")
	}
	return cardSource
}

// sourceRow — подпись источника в таблице: «Источник: X» или «Источники: X · Y», если данные тайтла собраны из нескольких.
func sourceRow(lang string, c cardData) string {
	key := "diary.card_source"
	if len(c.Sources) > 1 {
		key = "diary.card_sources"
	}
	return i18n.T(lang, key, "source", sourceLabel(c))
}

// cardTable рисует таблицу карточки.
func cardTable(lang string, c cardData) string {
	rows := [][]spa.Cell{{{Text: c.Name, Span: 3, MaxLines: 3}}}
	if c.NameOrig != "" && !strings.EqualFold(c.NameOrig, c.Name) {
		rows = append(rows, []spa.Cell{{Text: c.NameOrig, Span: 3, MaxLines: 2}})
	}

	year := "—"
	if c.Year != nil {
		year = strconv.Itoa(int(*c.Year))
	}
	kind := kindShort(lang, c.Kind)
	status := releaseLabel(lang, c.Media, c.ReleaseStatus)
	facts := status
	if e := episodesLine(lang, c); e != "" {
		facts = e + " · " + status
		if spa.DisplayWidth(facts) > cardCols[2] {
			facts = e + "\n" + status // не помещается в одну строку: серии и статус выхода — двумя строками
		}
	}
	rows = append(rows, []spa.Cell{{Text: kind, MaxLines: 2}, spa.C(year), {Text: facts, MaxLines: 3}})

	score := "—"
	if c.Score != nil {
		score = i18n.T(lang, "diary.card_score", "score", fmt.Sprintf("%.1f", *c.Score))
	}
	rows = append(rows, []spa.Cell{{Text: score, Span: 2}, spa.C(sourceLabel(c))})
	return spa.Table(cardCols, rows...)
}

// kindShort — вид тайтла для узкой колонки: «ТВ» вместо «ТВ-сериал».
func kindShort(lang string, kind *string) string {
	if kind != nil && *kind == "tv" {
		return i18n.T(lang, "diary.kind_short_tv")
	}
	if l := kindLabel(lang, kind); l != "" {
		return l
	}
	return "—"
}

// cardTail — строки карточки, которые относятся к дневнику (статус, прогресс, оценка, заметка), обычным текстом.
func cardTail(lang string, c cardData) []string {
	book := bookLines(lang, c)
	if !c.InDiary {
		return book
	}
	lines := []string{i18n.T(lang, "diary.card_status", "status", statusIn(lang, c.Media, c.Status))}
	if !c.announced() {
		lines = append(lines, words(lang, c.Media, "diary.card_progress", "bar", progressBar(c.Progress, c.EpisodesTotal)))
		if c.Media == manga {
			lines = append(lines, i18n.T(lang, "diary.card_progress_volumes", "bar", progressBar(c.Volumes, c.VolumesTotal)))
		}
	}
	if c.Rating != nil {
		lines = append(lines, i18n.T(lang, "diary.card_rating", "rating", *c.Rating))
	}
	if c.Note != nil && *c.Note != "" {
		lines = append(lines, i18n.T(lang, "diary.card_note", "note", spa.Truncate(*c.Note, 200)))
	}
	if c.AdvisedBy != "" {
		lines = append(lines, i18n.T(lang, "diary.advised_"+c.AdvisedBy))
	}
	if c.Known > 0 {
		lines = append(lines, i18n.T(lang, "diary.known", "last", c.Known))
	}
	return append(lines, book...)
}

// cardRich — тело карточки для Rich Message: настоящая таблица Telegram с рамкой (постер Screen ставит над ней сам). Блоки сверху вниз:
//  1. таблица тайтла: четыре колонки (вид, год, серии, статус выхода), последняя строка — «Источник: Shikimori» и оценка справа;
//  2. для записи дневника — отдельная таблица «Статус / Прогресс / Моя оценка» с кнопками-карандашами в третьей колонке, последней строкой — кто из маскотов посоветовал;
//  3. кнопки inline, вставленные прямо в текст: ряд «−1 / +1 серия» и ряд «С нуля / Просмотрено» (сразу к началу и сразу до конца);
//  4. заметка — отдельная таблица из двух ячеек: заголовок «Заметка» с карандашом сверху, текст снизу; без заметки таблицы нет (её добавляет кнопка «Добавить заметку» под карточкой).
//
// Все ячейки таблиц, включая заметку, выровнены по центру.
func cardRich(lang string, c cardData, head string, inline [][]Button, edit *cardEdit) string {
	const cols = 4
	rows := [][]spa.RichCell{{{Text: spa.Truncate(c.Name, 200), Colspan: cols, Bold: true}}}
	if c.NameOrig != "" && !strings.EqualFold(c.NameOrig, c.Name) {
		rows = append(rows, []spa.RichCell{{Text: spa.Truncate(c.NameOrig, 200), Colspan: cols}})
	}
	year := "—"
	if c.Year != nil {
		year = strconv.Itoa(int(*c.Year))
	}
	episodes := episodesLine(lang, c)
	if episodes == "" {
		episodes = "—"
	}
	rows = append(rows, []spa.RichCell{
		{Text: kindShort(lang, c.Kind)}, {Text: year}, {Text: episodes}, {Text: releaseLabel(lang, c.Media, c.ReleaseStatus)},
	})
	// Оценка прижата вправо в одну колонку, источник занимает остальное.
	score := "—"
	if c.Score != nil {
		score = i18n.T(lang, "diary.card_score", "score", fmt.Sprintf("%.1f", *c.Score))
	}
	srcCell := spa.RichCell{Text: sourceRow(lang, c), Colspan: cols - 1}
	if c.SourceEdit != nil {
		srcCell.HTML = spa.RichInlineButton(*c.SourceEdit)
	}
	rows = append(rows, []spa.RichCell{srcCell, {Text: score}})

	var b strings.Builder
	if head != "" {
		b.WriteString("<p><b>" + spa.HTMLEscape(head) + "</b></p>")
	}
	b.WriteString(spa.RichTable(rows...))
	if c.Invite != nil {
		b.WriteString("<p><b>" + i18n.T(lang, "diary.mascot_"+string(c.Invite.Mascot)) + "</b></p><p>" + spa.HTMLEscape(c.Invite.Line) + "</p>")
	}
	for _, line := range bookFacts(lang, c) {
		b.WriteString("<p>" + spa.HTMLEscape(line) + "</p>")
	}

	if c.InDiary {
		// Три колонки: подпись, значение и маленькая кнопка-карандаш (если она есть), которая открывает редактирование этой строки.
		pencil := func(b Button) spa.RichCell {
			if edit == nil {
				return spa.RichCell{}
			}
			return spa.RichCell{HTML: spa.RichInlineButton(b)}
		}
		var statusBtn, rateBtn, noteBtn Button
		if edit != nil {
			statusBtn, rateBtn, noteBtn = edit.Status, edit.Rate, edit.Note
		}
		rating := "—"
		if c.Rating != nil {
			rating = i18n.T(lang, "diary.row_rating_value", "rating", *c.Rating)
		}
		// Сетка из шести колонок: подпись — две, значение — три, карандаш — одна (колонка с карандашом узкая, а не треть таблицы);
		// полоска прогресса занимает значение и карандаш.
		narrow := func(c spa.RichCell) spa.RichCell {
			c.Colspan = 1
			return c
		}
		mine := [][]spa.RichCell{
			{{Text: i18n.T(lang, "diary.row_status"), Bold: true, Colspan: 2}, {Text: statusIn(lang, c.Media, c.Status), Colspan: 3}, narrow(pencil(statusBtn))},
		}
		// У анонса прогресса нет: смотреть пока нечего, шкала «0 / ?» только мешает.
		if !c.announced() {
			mine = append(mine, []spa.RichCell{{Text: words(lang, c.Media, "diary.row_progress"), Bold: true, Colspan: 2}, {Text: progressBar(c.Progress, c.EpisodesTotal), Colspan: 4}})
			if c.Media == manga {
				mine = append(mine, []spa.RichCell{{Text: i18n.T(lang, "diary.row_volumes"), Bold: true, Colspan: 2}, {Text: progressBar(c.Volumes, c.VolumesTotal), Colspan: 4}})
			}
		}
		if c.Known > 0 {
			mine = append(mine, []spa.RichCell{{Text: i18n.T(lang, "diary.known", "last", c.Known), Colspan: 6}})
		}
		// Строки «Моя оценка» нет, пока оценка не выставлена: её ставит кнопка «Оценить» под карточкой, после чего строка появляется с кнопкой изменения.
		if c.Rating != nil {
			mine = append(mine, []spa.RichCell{{Text: i18n.T(lang, "diary.row_rating"), Bold: true, Colspan: 2}, {Text: rating, Colspan: 3}, narrow(pencil(rateBtn))})
		}
		if c.AdvisedBy != "" {
			mine = append(mine, []spa.RichCell{{Text: i18n.T(lang, "diary.advised_"+c.AdvisedBy), Colspan: 6}})
		}
		b.WriteString(spa.RichTable(mine...))
		for _, r := range inline {
			b.WriteString(spa.RichButtons("center", r...))
		}
		// Ссылка для просмотра — кнопка между рядом серий и заметкой; Изм. открывает её редактирование.
		if len(c.LinkRow) > 0 {
			b.WriteString(spa.RichButtons("center", c.LinkRow...))
		}
		// Заметка — отдельная таблица из двух ячеек: заголовок с карандашом сверху, текст (или прочерк) снизу.
		// Таблицы заметки нет, пока самой заметки нет: добавляется кнопкой «Добавить заметку» внизу (см. cardView), после чего появляется таблица с карандашом.
		if c.Note != nil && *c.Note != "" {
			header := spa.RichCell{Text: i18n.T(lang, "diary.row_note"), Header: true}
			if edit != nil {
				header.HTML = spa.RichInlineButton(noteBtn)
			}
			b.WriteString(spa.RichTable([]spa.RichCell{header}, []spa.RichCell{{Text: *c.Note}}))
		}
	}
	return b.String()
}

// cardScreen собирает экран карточки (Rich — для Telegram с Rich Messages, Text/Plain — запасной вариант): заголовок head (может быть пустым), таблица, хвост дневника. Text — MarkdownV2 для Telegram,
// Plain — тот же экран без разметки на случай, если Telegram её отклонит. Вся длина укладывается в подпись к фото (1024):
// названия ограничены по числу строк, заметка — 200 символов, поэтому текст не режется посреди разметки.
// cardEdit — кнопки редактирования записи: в rich это карандаши в ячейках таблиц.
type cardEdit struct{ Status, Rate, Note Button }

func cardScreen(lang string, c cardData, head string, inline [][]Button, edit *cardEdit) View {
	table := cardTable(lang, c)
	tail := cardTail(lang, c)

	md := spa.CodeBlock(table)
	plain := table
	if len(tail) > 0 {
		md += "\n\n" + spa.EscapeMarkdown(strings.Join(tail, "\n"))
		plain += "\n\n" + strings.Join(tail, "\n")
	}
	if head != "" {
		md = spa.EscapeMarkdown(head) + "\n\n" + md
		plain = head + "\n\n" + plain
	}
	v := View{TitleID: c.ID, Text: md, Plain: plain, Markdown: true, Rich: cardRich(lang, c, head, inline, edit)}
	v.Inline = inline
	if c.Poster != nil {
		v.Poster = *c.Poster
	}
	return v
}
