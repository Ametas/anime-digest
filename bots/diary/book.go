package main

import (
	"context"
	"strconv"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// Манга, по которой снято аниме: до какой главы оно дошло и с какой читать дальше. Всё решает API, бот показывает первый источник:
// API ставит вперёд тот, о чьих главах знает.

func bookOf(list *[]apiclient.AnimeSource) *apiclient.AnimeSource {
	if list == nil || len(*list) == 0 {
		return nil
	}
	return &(*list)[0]
}

// fillBook спрашивает первоисточник аниме для карточки, собранной из ответа дневника: в нём его нет, а досмотревшему сезон он нужнее всего.
func (b *Bot) fillBook(ctx context.Context, c *cardData) {
	if c.Media == manga || c.ID <= 0 {
		return
	}
	if card, err := b.api.Title(ctx, c.ID); err == nil && card != nil {
		c.Source = bookOf(card.Title.AdaptedFrom)
	}
}

// chapterText — номер главы без лишних нулей: 80, 81.5.
func chapterText(n float64) string { return strconv.FormatFloat(n, 'f', -1, 64) }

// bookLines — строки карточки аниме о главах; пусто, если о них ничего не известно (кнопка на мангу при этом есть).
func bookLines(lang string, c cardData) []string {
	if c.Source == nil || c.Source.Coverage == nil {
		return nil
	}
	cover, kind := c.Source.Coverage, kindLabel(lang, c.Source.Title.Kind)
	if cover.To == nil {
		if cover.Volume == nil {
			return nil
		}
		return []string{i18n.T(lang, "diary.book_covered_volume", "kind", kind, "volume", *cover.Volume)}
	}
	lines := []string{i18n.T(lang, "diary.book_covered", "kind", kind, "bar", progressBar(int32(*cover.To), cover.Total))}
	if cover.Next != nil {
		lines = append(lines, i18n.T(lang, "diary.book_next", "chapter", chapterText(*cover.Next)))
	} else {
		lines = append(lines, i18n.T(lang, "diary.book_whole"))
	}
	if cover.Differs {
		lines = append(lines, i18n.T(lang, "diary.book_differs"))
	}
	return lines
}

// appendBook добавляет кнопку, которая открывает карточку манги; возврат — на эту карточку.
func appendBook(lang string, rows [][]Button, c cardData) [][]Button {
	if c.Source == nil || c.ID <= 0 {
		return rows
	}
	kind := kindLabel(lang, c.Source.Title.Kind)
	text := i18n.T(lang, "diary.btn_book", "kind", kind)
	if cover := c.Source.Coverage; cover != nil && cover.Next != nil {
		text = i18n.T(lang, "diary.btn_book_from", "kind", kind, "chapter", chapterText(*cover.Next))
	}
	return append(rows, row(btn(text, actTitle, strconv.FormatInt(c.Source.Title.Id, 10), backCard(c.ID))))
}
