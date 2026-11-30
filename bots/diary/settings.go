package main

import (
	"context"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

func (b *Bot) showSettings(ctx context.Context, s *botmw.Session, cur msgRef) {
	st, err := b.api.DiarySettings(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.renderSettings(ctx, s, cur, st)
}

func (b *Bot) renderSettings(ctx context.Context, s *botmw.Session, cur msgRef, st *apiclient.DiarySettings) {
	sources, _ := b.sources(ctx)
	b.render(ctx, s, cur, settingsView(s.Lang, st, b.mw.HubLink(ctx, botmw.StartParams{From: "diary"}), sources))
}

// setFlag выставляет один флаг в абсолютное значение; второй сохраняется как есть.
func (b *Bot) setFlag(ctx context.Context, s *botmw.Session, cur msgRef, which string, on bool) {
	st, err := b.api.DiarySettings(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	req := apiclient.PutDiarySettings{ListPublic: st.ListPublic, NotifyNewEpisodes: st.NotifyNewEpisodes}
	switch which {
	case "p":
		req.ListPublic = on
	case "g":
		req.GroupFranchises = &on
	case "m":
		req.MainStoryOnly = &on
	default:
		req.NotifyNewEpisodes = on
	}
	st, err = b.api.DiarySetSettings(ctx, req)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.renderSettings(ctx, s, cur, st)
}

// setPreferredSource выбирает источник, чьи названия, постер и описание пользователь предпочитает; `-` возвращает общий приоритет каталога.
func (b *Bot) setPreferredSource(ctx context.Context, s *botmw.Session, cur msgRef, code string) string {
	st, err := b.api.DiarySettings(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return ""
	}
	value := ""
	if code != "-" {
		sources, _ := b.sources(ctx)
		if !hasSource(sources, code) {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		value = code
	}
	st, err = b.api.DiarySetSettings(ctx, apiclient.PutDiarySettings{ListPublic: st.ListPublic, NotifyNewEpisodes: st.NotifyNewEpisodes, PreferredSource: &value})
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return ""
	}
	b.renderSettings(ctx, s, cur, st)
	return ""
}

// routeSettings выполняет кнопки группы «настройки модуля»; ok=false — это кнопка другой группы.
func (b *Bot) routeSettings(ctx context.Context, s *botmw.Session, cur msgRef, cb callback) (toast string, ok bool) {
	switch cb.Action {
	case actPrefSource:
		return b.setPreferredSource(ctx, s, cur, cb.Arg(0)), true
	case actSettings:
		b.showSettings(ctx, s, cur)
	case actSetFlag:
		if (cb.Arg(0) != "p" && cb.Arg(0) != "n" && cb.Arg(0) != "g" && cb.Arg(0) != "m") || !cb.IsFlag(1) {
			return staleToast(s), true
		}
		b.setFlag(ctx, s, cur, cb.Arg(0), cb.Arg(1) == "1")
	default:
		return "", false
	}
	return "", true
}
