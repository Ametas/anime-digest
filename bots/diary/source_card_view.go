package main

import (
	"hash/fnv"
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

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
	data.withManga(c.Manga, nil)
	add := actSourceAdd
	if data.Media == manga {
		add = actMangaAdd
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
			btn(i18n.T(lang, "diary.btn_add_planned"), add, c.Source, c.ExternalId, "p", back),
			btn(words(lang, data.Media, "diary.btn_add_watching"), add, c.Source, c.ExternalId, "w", back),
		))
	}
	if c.Url != nil && *c.Url != "" {
		v.Rows = append(v.Rows, row(Button{Text: i18n.T(lang, "diary.source_link"), URL: *c.Url}))
	}
	return v
}
