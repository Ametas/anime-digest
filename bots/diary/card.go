package main

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// Карточка тайтла — таблица в блоке кода (Telegram не умеет таблиц, моноширинный блок MarkdownV2 — единственный способ
// выровнять столбцы), под ней обычным текстом то, что относится к дневнику. Ширина таблицы — 36 знакомест: так она помещается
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
	status := i18n.T(lang, "diary.rel_"+c.ReleaseStatus)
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
	rows = append(rows, []spa.Cell{{Text: score, Span: 2}, spa.C(cardSource)})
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
	if !c.InDiary {
		return nil
	}
	lines := []string{i18n.T(lang, "diary.card_status", "status", statusLabel(lang, c.Status)),
		i18n.T(lang, "diary.card_progress", "bar", progressBar(c.Progress, c.EpisodesTotal))}
	if c.Rating != nil {
		lines = append(lines, i18n.T(lang, "diary.card_rating", "rating", *c.Rating))
	}
	if c.Note != nil && *c.Note != "" {
		lines = append(lines, i18n.T(lang, "diary.card_note", "note", spa.Truncate(*c.Note, 200)))
	}
	return lines
}

// cardScreen собирает экран карточки: заголовок head (может быть пустым), таблица, хвост дневника. Text — MarkdownV2 для Telegram,
// Plain — тот же экран без разметки на случай, если Telegram её отклонит. Вся длина укладывается в подпись к фото (1024):
// названия ограничены по числу строк, заметка — 200 символов, поэтому текст не режется посреди разметки.
func cardScreen(lang string, c cardData, head string) View {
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
	v := View{TitleID: c.ID, Text: md, Plain: plain, Markdown: true}
	if c.Poster != nil {
		v.Poster = *c.Poster
	}
	return v
}
