package main

import (
	"context"
	"errors"
	"strconv"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

func (b *Bot) showCard(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string, o cardOpts) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	card, err := b.api.Title(ctx, id)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	b.renderCard(ctx, s, cur, card, back, o)
	return ""
}

func (b *Bot) renderCard(ctx context.Context, s *botmw.Session, cur msgRef, card *apiclient.TitleCard, back string, o cardOpts) {
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	_ = b.store.SetDub(ctx, s.TelegramID, card.Title.Id, card.DubSubscriptionAvailable, card.DubSubscribed)
	c := cardFromTitle(card)
	b.fillCardExtras(ctx, &c)
	b.render(ctx, s, cur, cardView(s.Lang, c, back, o))
}

// showCardPages показывает карточку с развёрткой номеров записей франшизы (блок номеров — block, с нуля).
func (b *Bot) showCardPages(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string, block int) string {
	if id == 0 {
		return staleToast(s)
	}
	card, err := b.api.Title(ctx, id)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	_ = b.store.SetDub(ctx, s.TelegramID, card.Title.Id, card.DubSubscriptionAvailable, card.DubSubscribed)
	c := cardFromTitle(card)
	b.fillCardExtras(ctx, &c)
	b.render(ctx, s, cur, cardGridView(s.Lang, c, back, cardOpts{}, block))
	return ""
}

// fillCardExtras дополняет карточку записи дневника тем, что лежит отдельно от записи: соседи по франшизе и ссылка для просмотра.
func (b *Bot) fillCardExtras(ctx context.Context, c *cardData) {
	b.fillNeighbors(ctx, c)
	b.fillWatchLink(ctx, c)
	if c.Media == manga {
		list, err := b.api.SearchSources(ctx)
		c.Chapters = err == nil && list != nil && list.Chapters
	}
	if c.ID > 0 {
		c.AppURL = b.mw.AppLink(ctx, "anime-"+strconv.FormatInt(c.ID, 10))
	}
}

// fillNeighbors спрашивает у API соседей записи по франшизе для кнопок «Пред / След». Только для записи дневника, у тайтла которой есть франшиза;
// без ответа кнопок просто нет.
func (b *Bot) fillNeighbors(ctx context.Context, c *cardData) {
	if !c.InDiary || c.FranchiseID == nil || c.ID <= 0 {
		return
	}
	if n, err := b.api.EntryNeighbors(ctx, c.ID); err == nil {
		c.Neighbors = n
	}
}

// showSourcePick — выбор источника данных из карточки: тот же личный приоритет, что в настройках (действует для всех тайтлов). Нужно два источника и больше.
func (b *Bot) showSourcePick(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id == 0 {
		return staleToast(s)
	}
	sources, _ := b.sources(ctx)
	if len(sources) < 2 {
		return i18n.T(s.Lang, "diary.pick_single")
	}
	card, err := b.api.Title(ctx, id)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	b.render(ctx, s, cur, sourcePickView(s.Lang, sources, card.Title.ChosenSource, id, back))
	return ""
}

// setSourceFromCard выбирает источник данных ДЛЯ ЭТОГО ТАЙТЛА и возвращает на карточку. Если у остальных тайтлов его франшизы такой источник
// есть, спрашивает, перепривязать ли всю франшизу; нет данных выбранного источника у самого тайтла — подсказка, что показаны общие.
func (b *Bot) setSourceFromCard(ctx context.Context, s *botmw.Session, cur msgRef, code string, id int64, back string) string {
	if id == 0 {
		return staleToast(s)
	}
	value := ""
	if code != "-" {
		sources, _ := b.sources(ctx)
		if !hasSource(sources, code) {
			return staleToast(s)
		}
		value = code
	}
	res, err := b.api.TitleSetSource(ctx, id, value)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	if res.Franchise != nil && value != "" {
		sources, _ := b.sources(ctx)
		b.render(ctx, s, cur, franchiseSourceAskView(s.Lang, sourceName(sources, value), res.Franchise, value, id, back))
		return ""
	}
	return b.showCardAfterSource(ctx, s, cur, id, back, value)
}

// showCardAfterSource показывает карточку с новым источником; подсказка, если у тайтла нет данных этого источника.
func (b *Bot) showCardAfterSource(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back, code string) string {
	card, err := b.api.Title(ctx, id)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	b.renderCard(ctx, s, cur, card, back, cardOpts{})
	if code != "" {
		for _, src := range card.Title.Sources {
			if src.Code == code {
				return ""
			}
		}
		sources, _ := b.sources(ctx)
		return i18n.T(s.Lang, "diary.pref_no_data", "source", sourceName(sources, code))
	}
	return ""
}

// applyFranchiseSource — человек согласился перепривязать всю франшизу к источнику.
func (b *Bot) applyFranchiseSource(ctx context.Context, s *botmw.Session, cur msgRef, franchise int64, code string, id int64, back string) string {
	sources, _ := b.sources(ctx)
	if franchise == 0 || id == 0 || !hasSource(sources, code) {
		return staleToast(s)
	}
	res, err := b.api.FranchiseSetSource(ctx, franchise, code)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	if toast := b.showCardAfterSource(ctx, s, cur, id, back, ""); toast != "" {
		return toast
	}
	key := "diary.franchise_source_done"
	if res.Missing > 0 {
		key = "diary.franchise_source_partial"
	}
	return i18n.T(s.Lang, key, "titles", titlesOf(s.Lang, res.Updated), "source", sourceName(sources, code))
}

// entryView рисует карточку из ответа дневника; completed_now → поздравление и сетка оценки.
func (b *Bot) entryView(ctx context.Context, s *botmw.Session, e *apiclient.Entry, back string) View {
	c := cardFromEntry(e)
	b.fillCardExtras(ctx, &c)
	b.fillBook(ctx, &c)
	// В ответе дневника флагов озвучки нет: берём то, что API сообщил при показе карточки этого тайтла.
	if avail, sub, ok, _ := b.store.Dub(context.Background(), s.TelegramID, e.Title.Id); ok {
		c.DubAvailable, c.DubSubscribed = avail, sub
	}
	return cardView(s.Lang, c, back, cardOpts{JustCompleted: e.CompletedNow})
}

// entryFailed показывает ошибку действия над записью; возвращает подсказку-тост, если экран менять не нужно.
func (b *Bot) entryFailed(ctx context.Context, s *botmw.Session, cur msgRef, err error, back string) string {
	if ae, ok := apiclient.AsAPIError(err); ok {
		switch ae.Code {
		case "limit_exceeded", "feature_disabled":
			b.render(ctx, s, cur, b.limitView(ctx, s, ae, back))
			return ""
		case "invalid_payload":
			// Правило записи не позволило (например, серия ещё не вышла): экран остаётся, человеку понятно говорим почему.
			b.log.Info("entry rule rejected", "request_id", s.RequestID, "detail", ae.Detail)
			return i18n.T(s.Lang, "diary.err_no_episode")
		case "not_found":
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.err_entry_gone")))
			return ""
		}
	}
	b.render(ctx, s, cur, b.failView(s, err, back))
	return ""
}

func (b *Bot) addEntry(ctx context.Context, s *botmw.Session, cur msgRef, id int64, st, back string) string {
	status := statusCodes[st]
	if id == 0 || (st != "p" && st != "w") {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	status2 := apiclient.Status(status)
	res, err := b.api.DiaryAdd(ctx, apiclient.CreateEntry{TitleId: id, Status: &status2})
	if err != nil {
		return b.entryFailed(ctx, s, cur, err, back)
	}
	b.render(ctx, s, cur, b.entryView(ctx, s, &res.Entry, back))
	return i18n.T(s.Lang, "diary.added_toast")
}

// showSourceCard — карточка результата поиска, которого нет в каталоге (данные из источника, в БД ничего не пишется).
func (b *Bot) showSourceCard(ctx context.Context, s *botmw.Session, cur msgRef, media apiclient.MediaType, source, externalID, back string) string {
	if source == "" || externalID == "" {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	card, err := b.api.SourceTitle(ctx, media, source, externalID)
	if err != nil || card == nil {
		if err == nil {
			err = errors.New("empty source card")
		}
		b.sourceFailed(ctx, s, cur, err, back)
		return ""
	}
	// Тайтл уже в каталоге (например, добавлен из другого источника): обычная карточка со всеми действиями.
	if card.TitleId != nil {
		return b.showCard(ctx, s, cur, *card.TitleId, back, cardOpts{})
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.render(ctx, s, cur, sourceCardView(s.Lang, card, back))
	return ""
}

// addFromSource добавляет результат поиска в дневник и показывает обычную карточку уже добавленного тайтла.
func (b *Bot) addFromSource(ctx context.Context, s *botmw.Session, cur msgRef, media apiclient.MediaType, source, externalID, st, back string) string {
	status := statusCodes[st]
	if source == "" || externalID == "" || (st != "p" && st != "w") {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	status2 := apiclient.Status(status)
	req := apiclient.AddFromSource{Source: source, ExternalId: externalID, Status: &status2}
	if media == manga {
		req.Media = &media
	}
	res, err := b.api.DiaryAddFromSource(ctx, req)
	if err != nil {
		return b.sourceAddFailed(ctx, s, cur, err, back)
	}
	b.render(ctx, s, cur, b.entryView(ctx, s, &res.Entry, back))
	return i18n.T(s.Lang, "diary.added_toast")
}

// sourceFailed — ошибка чтения карточки источника: лимит запросов и недоступность источника говорят по-своему, остальное — общий экран ошибки.
func (b *Bot) sourceFailed(ctx context.Context, s *botmw.Session, cur msgRef, err error, back string) {
	if ae, ok := apiclient.AsAPIError(err); ok {
		switch ae.Code {
		case "not_found":
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.source_title_gone")))
			return
		case "rate_limited", "source_unavailable":
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.source_busy")))
			return
		}
	}
	b.render(ctx, s, cur, b.failView(s, err, back))
}

// sourceAddFailed — ошибка добавления из источника; возвращает подсказку-тост, если экран менять не нужно.
func (b *Bot) sourceAddFailed(ctx context.Context, s *botmw.Session, cur msgRef, err error, back string) string {
	if ae, ok := apiclient.AsAPIError(err); ok {
		switch ae.Code {
		case "conflict":
			return i18n.T(s.Lang, "diary.source_cannot_add")
		case "rate_limited", "source_unavailable":
			return i18n.T(s.Lang, "diary.source_busy")
		}
	}
	return b.entryFailed(ctx, s, cur, err, back)
}

// routeTitle выполняет кнопки группы «карточка тайтла, правка записи, источник данных, озвучка»; ok=false — это кнопка другой группы.
func (b *Bot) routeTitle(ctx context.Context, s *botmw.Session, cur msgRef, cb callback) (toast string, ok bool) {
	switch cb.Action {
	case actSourcePick:
		return b.showSourcePick(ctx, s, cur, cb.TitleID(0), cb.Arg(1)), true
	case actSourceSet:
		return b.setSourceFromCard(ctx, s, cur, cb.Arg(0), cb.TitleID(1), cb.Arg(2)), true
	case actFranchiseSource:
		return b.applyFranchiseSource(ctx, s, cur, cb.TitleID(0), cb.Arg(1), cb.TitleID(2), cb.Arg(3)), true
	case actDubSet:
		on := cb.Arg(1) == "1"
		if cb.TitleID(0) == 0 || !cb.IsFlag(1) {
			return staleToast(s), true
		}
		return b.setDub(ctx, s, cur, cb.TitleID(0), on, cb.Arg(2)), true
	case actDubList:
		b.showDubList(ctx, s, cur)
	case actSourceItem:
		return b.showSourceCard(ctx, s, cur, anime, cb.Arg(0), cb.Arg(1), cb.Arg(2)), true
	case actMangaItem:
		return b.showSourceCard(ctx, s, cur, manga, cb.Arg(0), cb.Arg(1), cb.Arg(2)), true
	case actSourceAdd:
		return b.addFromSource(ctx, s, cur, anime, cb.Arg(0), cb.Arg(1), cb.Arg(2), cb.Arg(3)), true
	case actMangaAdd:
		return b.addFromSource(ctx, s, cur, manga, cb.Arg(0), cb.Arg(1), cb.Arg(2), cb.Arg(3)), true
	case actTitle:
		return b.showCard(ctx, s, cur, cb.TitleID(0), cb.Arg(1), cardOpts{}), true
	case actInvite:
		return b.answerInvite(ctx, s, cur, cb.TitleID(0), cb.Arg(1), cb.Arg(2)), true
	case actKnownRead:
		return b.markKnownRead(ctx, s, cur, cb.TitleID(0), cb.Arg(1)), true
	case actCardPages:
		block, ok := cb.Int(2)
		if !ok || block < 0 {
			return staleToast(s), true
		}
		return b.showCardPages(ctx, s, cur, cb.TitleID(0), cb.Arg(1), block), true
	case actAdd:
		return b.addEntry(ctx, s, cur, cb.TitleID(0), cb.Arg(1), cb.Arg(2)), true
	case actProgress:
		n, ok := cb.Int(1)
		if !ok || n < 0 {
			return staleToast(s), true
		}
		return b.setProgress(ctx, s, cur, cb.TitleID(0), int32(n), cb.Arg(2)), true
	case actStatusMenu:
		b.pickStatus(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actEpisodeAsk:
		return b.askNumber(ctx, s, cur, episodes, cb.TitleID(0), cb.Arg(1)), true
	case actVolumeAsk:
		return b.askNumber(ctx, s, cur, volumes, cb.TitleID(0), cb.Arg(1)), true
	case actVolume:
		n, ok := cb.Int(1)
		if !ok || n < 0 {
			return staleToast(s), true
		}
		return b.patchAndShow(ctx, s, cur, cb.TitleID(0), volumes.patch(int32(n)), cb.Arg(2), ""), true
	case actResetAsk:
		return b.askReset(ctx, s, cur, cb.TitleID(0), cb.Arg(1)), true
	case actResetYes:
		return b.setProgress(ctx, s, cur, cb.TitleID(0), 0, cb.Arg(1)), true
	case actStatusSet:
		return b.setStatus(ctx, s, cur, cb.TitleID(0), cb.Arg(1), cb.Arg(2), false), true
	case actStatusYes:
		return b.setStatus(ctx, s, cur, cb.TitleID(0), "p", cb.Arg(1), true), true
	case actRateMenu:
		b.pickRating(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actRateSet:
		n, ok := cb.Int(1)
		if !ok || n < 0 || n > 10 {
			return staleToast(s), true
		}
		return b.setRating(ctx, s, cur, cb.TitleID(0), n, cb.Arg(2)), true
	case actNoteAsk:
		b.askNote(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actLinkMenu:
		b.pickLink(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actLinkAsk:
		b.askLink(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actLinkDel:
		return b.deleteLink(ctx, s, cur, cb.TitleID(0), cb.Arg(1)), true
	case actNoteClear:
		return b.patchAndShow(ctx, s, cur, cb.TitleID(0), apiclient.EntryPatch{Note: apiclient.Clear[string]()}, cb.Arg(1), ""), true
	case actDelAsk:
		b.askDelete(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actDelYes:
		return b.deleteEntry(ctx, s, cur, cb.TitleID(0), cb.Arg(1)), true
	default:
		return "", false
	}
	return "", true
}
