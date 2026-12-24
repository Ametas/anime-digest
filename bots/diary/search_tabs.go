package main

import (
	"context"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// catalogSource — код своего каталога среди источников поиска (так его называет API).
const catalogSource = "catalog"

// searchTabs — вкладки поиска: каталог и источники, доступные пользователю. Где искать новый запрос, решает API, вкладка — выбор человека.
func (b *Bot) searchTabs(ctx context.Context, lang string) []apiclient.SourceInfo {
	sources, _ := b.sources(ctx)
	return append([]apiclient.SourceInfo{{
		Code: catalogSource, Name: i18n.T(lang, "diary.source_catalog"), Capabilities: apiclient.Capabilities{Franchises: true},
	}}, sources...)
}
