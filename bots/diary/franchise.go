package main

import (
	"context"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// openLoneTitle: франшизы нет (источник знает тайтл, но состава не дал) или в ней один тайтл без скрытых побочных историй — экран состава
// не нужен, открываем сам тайтл. handled=false — показывать экран состава. Единое правило для состава и карточки франшизы.
func (b *Bot) openLoneTitle(ctx context.Context, s *botmw.Session, cur msgRef, res *apiclient.FranchisePage, source, ext string, page, searchPage int) (toast string, handled bool) {
	lone := res.Status == apiclient.SearchStatusOk && page == 1 && !res.HasMore && len(res.Items) == 1 && res.SideTotal == 0
	if res.Status != apiclient.SearchStatusEmpty && !lone {
		return "", false
	}
	back := backSearch(searchPage)
	if lone {
		h := res.Items[0]
		if h.TitleId != nil {
			return b.showCard(ctx, s, cur, *h.TitleId, back, cardOpts{}), true
		}
		return b.showSourceCard(ctx, s, cur, anime, h.Source, h.ExternalId, back), true
	}
	return b.showSourceCard(ctx, s, cur, anime, source, ext, back), true
}

// startFranchise — общее начало экранов франшизы из поиска: проверка кнопки, страница ожидания, список источников и страница состава.
// ok=false — ответ уже дан (устаревшая кнопка или экран ошибки); toast — подсказка для устаревшей кнопки.
func (b *Bot) startFranchise(ctx context.Context, s *botmw.Session, cur msgRef, source, ext string, page, searchPage int) (res *apiclient.FranchisePage, sources []apiclient.SourceInfo, shown msgRef, toast string, ok bool) {
	if !isSourceCode(source) || !isDigits(ext) || page < 1 || searchPage < 1 {
		return nil, nil, cur, staleToast(s), false
	}
	if ref := b.render(ctx, s, cur, franchiseWaitView(s.Lang, searchPage)); ref.ID != 0 {
		cur = ref
	}
	sources, _ = b.sources(ctx)
	res, ok = b.fetchFranchise(ctx, s, cur, source, ext, page, searchPage)
	return res, sources, cur, "", ok
}

// showFranchise показывает состав франшизы: страницу участников в порядке выхода. searchPage — страница поиска, откуда пришли.
func (b *Bot) showFranchise(ctx context.Context, s *botmw.Session, cur msgRef, source, ext string, page, searchPage int) string {
	return b.showFranchisePage(ctx, s, cur, source, ext, page, searchPage, nil)
}

// showFranchisePage — то же, но с развёрткой номеров страниц, если grid != nil (блок номеров — *grid).
func (b *Bot) showFranchisePage(ctx context.Context, s *botmw.Session, cur msgRef, source, ext string, page, searchPage int, grid *int) string {
	res, sources, cur, toast, ok := b.startFranchise(ctx, s, cur, source, ext, page, searchPage)
	if !ok {
		return toast
	}
	if toast, handled := b.openLoneTitle(ctx, s, cur, res, source, ext, page, searchPage); handled {
		return toast
	}
	fs := franchiseScreen{
		Lang: s.Lang, Source: source, SourceName: sourceName(sources, source), ExternalID: ext, Page: page, SearchPage: searchPage, Result: res,
	}
	if grid != nil {
		fs.Grid, fs.Block = true, *grid
	}
	b.render(ctx, s, cur, franchiseView(fs))
	return ""
}

// fetchFranchise читает страницу состава; сбой источника без ответа API превращается в «недоступен» с возможностью повтора.
// ok=false — экран ошибки уже показан.
func (b *Bot) fetchFranchise(ctx context.Context, s *botmw.Session, cur msgRef, source, ext string, page, searchPage int) (*apiclient.FranchisePage, bool) {
	res, err := b.api.SourceFranchise(ctx, source, ext, int64(page), perPage)
	if err != nil {
		if _, isAPI := apiclient.AsAPIError(err); isAPI {
			b.render(ctx, s, cur, b.failView(s, err, backSearch(searchPage)))
			return nil, false
		}
		b.log.Warn("source franchise got no answer", "source", source, "request_id", s.RequestID)
		res = &apiclient.FranchisePage{Source: source, Status: apiclient.SearchStatusUnavailable, Retryable: true, Page: int64(page)}
	}
	return res, true
}

// showFranchiseCard — карточка франшизы из поиска: сводка по составу, кнопки «добавить всё», «Состав» и переключатель «только основная история».
func (b *Bot) showFranchiseCard(ctx context.Context, s *botmw.Session, cur msgRef, source, ext string, searchPage int) string {
	res, sources, cur, toast, ok := b.startFranchise(ctx, s, cur, source, ext, 1, searchPage)
	if !ok {
		return toast
	}
	if toast, handled := b.openLoneTitle(ctx, s, cur, res, source, ext, 1, searchPage); handled {
		return toast
	}
	b.render(ctx, s, cur, franchiseCardView(franchiseScreen{
		Lang: s.Lang, Source: source, SourceName: sourceName(sources, source), ExternalID: ext, Page: 1, SearchPage: searchPage, Result: res,
	}))
	return ""
}

// addFranchiseFromSource добавляет весь состав франшизы из её карточки в поиске (с учётом «только основная история») и показывает карточку заново.
func (b *Bot) addFranchiseFromSource(ctx context.Context, s *botmw.Session, cur msgRef, source, ext, st string, searchPage int) string {
	if !isSourceCode(source) || !isDigits(ext) || searchPage < 1 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	status := apiclient.Status(statusCodes[st])
	res, err := b.api.DiaryAddFranchiseFromSource(ctx, source, ext, &status)
	if err != nil {
		switch {
		case apiclient.IsCode(err, "not_found"), apiclient.IsCode(err, "conflict"):
			return i18n.T(s.Lang, "diary.add_all_unknown")
		case apiclient.IsCode(err, "rate_limited"), apiclient.IsCode(err, "source_unavailable"):
			return i18n.T(s.Lang, "diary.source_busy")
		}
		if _, isAPI := apiclient.AsAPIError(err); !isAPI {
			return i18n.T(s.Lang, "diary.source_busy")
		}
		b.render(ctx, s, cur, b.failView(s, err, backSearch(searchPage)))
		return ""
	}
	if toast := b.showFranchiseCard(ctx, s, cur, source, ext, searchPage); toast != "" {
		return toast
	}
	return addAllSummary(s.Lang, res)
}

// setMainOnly сохраняет настройку «во франшизах только основная история» (целевое значение); остальные настройки не меняются.
// Возвращает подсказку, если сохранить не вышло (экран остаётся прежним).
func (b *Bot) setMainOnly(ctx context.Context, s *botmw.Session, on bool) string {
	st, err := b.api.DiarySettings(ctx)
	if err != nil {
		return i18n.T(s.Lang, "diary.source_busy")
	}
	if _, err := b.api.DiarySetSettings(ctx, apiclient.PutDiarySettings{ListPublic: st.ListPublic, NotifyNewEpisodes: st.NotifyNewEpisodes, MainStoryOnly: &on}); err != nil {
		return i18n.T(s.Lang, "diary.source_busy")
	}
	return ""
}

// showDiaryFranchise — экран франшизы дневника: все записи пользователя в ней. back — токен списка, откуда пришли (`l.<статус>.<сорт>.<стр>`).
func (b *Bot) showDiaryFranchise(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id <= 0 || !validOrigin(back) {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	f, err := b.api.DiaryFranchise(ctx, id)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	mainOnly := false // от настройки зависит, что добавит «весь состав»; не ответила — показываем «выкл»
	if cfg, err := b.api.DiarySettings(ctx); err == nil && cfg != nil {
		mainOnly = cfg.MainStoryOnly
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.render(ctx, s, cur, franchiseDiaryView(s.Lang, f, back, backFranchiseView(id, back), mainOnly))
	return ""
}

// addFranchiseAll добавляет в дневник весь состав франшизы и показывает экран франшизы заново; итог — во всплывающей подсказке.
func (b *Bot) addFranchiseAll(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id <= 0 || !validOrigin(back) {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	res, err := b.api.DiaryAddFranchise(ctx, id, nil)
	if err != nil {
		switch {
		case apiclient.IsCode(err, "not_found"), apiclient.IsCode(err, "conflict"):
			return i18n.T(s.Lang, "diary.add_all_unknown")
		case apiclient.IsCode(err, "rate_limited"), apiclient.IsCode(err, "source_unavailable"):
			return i18n.T(s.Lang, "diary.source_busy")
		}
		if _, isAPI := apiclient.AsAPIError(err); !isAPI {
			return i18n.T(s.Lang, "diary.source_busy") // ответа нет вовсе: можно повторить
		}
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	toast := b.showDiaryFranchise(ctx, s, cur, id, back)
	if toast != "" {
		return toast
	}
	return addAllSummary(s.Lang, res)
}

// routeFranchise выполняет кнопки группы «франшизы: из поиска и из дневника»; ok=false — это кнопка другой группы.
func (b *Bot) routeFranchise(ctx context.Context, s *botmw.Session, cur msgRef, cb callback) (toast string, ok bool) {
	switch cb.Action {
	case actFranchiseView:
		return b.showDiaryFranchise(ctx, s, cur, cb.TitleID(0), cb.Arg(1)), true
	case actFranchiseAdd:
		return b.addFranchiseAll(ctx, s, cur, cb.TitleID(0), cb.Arg(1)), true
	case actFranchiseCard:
		searchPage, ok := cb.Int(2)
		if !ok {
			return staleToast(s), true
		}
		return b.showFranchiseCard(ctx, s, cur, cb.Arg(0), cb.Arg(1), searchPage), true
	case actFranchiseSrcAdd:
		searchPage, ok := cb.Int(3)
		if !ok || (cb.Arg(2) != "p" && cb.Arg(2) != "w") {
			return staleToast(s), true
		}
		return b.addFranchiseFromSource(ctx, s, cur, cb.Arg(0), cb.Arg(1), cb.Arg(2), searchPage), true
	case actMainOnlyCard:
		searchPage, ok := cb.Int(3)
		if !ok || !cb.IsFlag(2) {
			return staleToast(s), true
		}
		if toast := b.setMainOnly(ctx, s, cb.Arg(2) == "1"); toast != "" {
			return toast, true
		}
		return b.showFranchiseCard(ctx, s, cur, cb.Arg(0), cb.Arg(1), searchPage), true
	case actMainOnlyDiary:
		if cb.TitleID(0) == 0 || !cb.IsFlag(1) {
			return staleToast(s), true
		}
		if toast := b.setMainOnly(ctx, s, cb.Arg(1) == "1"); toast != "" {
			return toast, true
		}
		return b.showDiaryFranchise(ctx, s, cur, cb.TitleID(0), cb.Arg(2)), true
	case actFranchise:
		page, ok1 := cb.Int(2)
		searchPage, ok2 := cb.Int(3)
		if !ok1 || !ok2 {
			return staleToast(s), true
		}
		return b.showFranchise(ctx, s, cur, cb.Arg(0), cb.Arg(1), page, searchPage), true
	case actFranchisePages:
		page, ok1 := cb.Int(2)
		searchPage, ok2 := cb.Int(3)
		block, ok3 := cb.Int(4)
		if !ok1 || !ok2 || !ok3 || block < 0 {
			return staleToast(s), true
		}
		return b.showFranchisePage(ctx, s, cur, cb.Arg(0), cb.Arg(1), page, searchPage, &block), true
	default:
		return "", false
	}
}
