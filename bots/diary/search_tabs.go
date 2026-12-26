package main

import (
	"context"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// catalogSource — код своего каталога среди источников поиска (так его называет API).
const catalogSource = "catalog"

// searchTabs — вкладки поиска в разделе: каталог и источники, доступные пользователю. Где искать новый запрос, решает API, вкладка — выбор человека.
// У манги остаются источники, которые её отдают, и нет режима «по франшизам».
func (b *Bot) searchTabs(ctx context.Context, lang string, media apiclient.MediaType) []apiclient.SourceInfo {
	sources, _ := b.sources(ctx)
	out := []apiclient.SourceInfo{{
		Code: catalogSource, Name: i18n.T(lang, "diary.source_catalog"), Capabilities: apiclient.Capabilities{Franchises: media != manga},
	}}
	for _, src := range sources {
		if media == manga {
			if !src.Manga {
				continue
			}
			src.Capabilities.Franchises = false
		}
		out = append(out, src)
	}
	return out
}
