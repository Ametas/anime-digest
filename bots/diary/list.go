package main

import (
	"context"
	"strconv"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

func (b *Bot) showList(ctx context.Context, s *botmw.Session, cur msgRef, code, sortCode string, page int) {
	media, name, _ := listCode(code)
	var status *apiclient.Status
	if name != "" {
		st := apiclient.Status(name)
		status = &st
	}
	sort := apiclient.Recent
	apiSort := apiclient.Recent
	if sortCode == "n" {
		sort, apiSort = apiclient.Name, apiclient.Name
	}
	// Вид списка помним: вкладка, сортировка и фильтры. Фильтры берём оттуда; сменились вкладка или сортировка — запоминаем их.
	var genre, rating int64
	saved, err := b.listMemory(ctx, s, media)
	if err == nil && saved != nil {
		if saved.GenreId != nil {
			genre = *saved.GenreId
		}
		if saved.Rating != nil {
			rating = int64(*saved.Rating)
		}
		if !sameStatus(saved.Status, status) || saved.Sort != apiSort {
			_ = b.rememberList(ctx, s, media, apiclient.ListView{Status: status, Sort: apiSort, GenreId: saved.GenreId, Rating: saved.Rating})
		}
	}
	// Группировка по франшизам включена настройкой (по умолчанию да); у манги франшиз нет. Курсоры списков разные, поэтому у режимов свой ключ.
	grouped := false
	if media == anime {
		if cfg, err := b.api.DiarySettings(ctx); err == nil && cfg != nil {
			grouped = cfg.GroupFranchises
		}
	}
	viewKey := code + "." + sortCode + ".x" + strconv.FormatInt(genre, 10) + ".r" + strconv.FormatInt(rating, 10)
	if grouped {
		viewKey += ".g"
	}
	cursor := ""
	if page > 1 {
		c, ok, _ := b.store.Cursor(ctx, s.TelegramID, viewKey, page)
		if !ok {
			page = 1 // курсор протух: начинаем с первой страницы
		}
		cursor = c
	}
	st := ""
	if status != nil {
		st = string(*status)
	}
	facets, _ := b.api.DiaryFacets(ctx, media, status, genre) // жанры для фильтров; без них список всё равно показываем
	ex := listExtra{Genre: genre, Rating: rating, Facets: facets, Media: media, Sections: b.mangaOn(ctx)}
	if grouped {
		res, err := b.api.DiaryGroups(ctx, status, sort, genre, rating, cursor, listPerPage)
		if err != nil {
			b.render(ctx, s, cur, b.failView(s, err, ""))
			return
		}
		if res.NextCursor != nil {
			_ = b.store.SetCursor(ctx, s.TelegramID, viewKey, page+1, *res.NextCursor)
		}
		sum, _ := b.api.DiarySummary(ctx, media)
		b.render(ctx, s, cur, groupedListView(s.Lang, st, sortCode, page, res, sum, ex))
		return
	}
	res, err := b.api.DiaryList(ctx, media, status, sort, genre, rating, cursor, listPerPage)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	if res.NextCursor != nil {
		_ = b.store.SetCursor(ctx, s.TelegramID, viewKey, page+1, *res.NextCursor)
	}
	sum, _ := b.api.DiarySummary(ctx, media) // счётчики; без них список всё равно показываем
	b.render(ctx, s, cur, listView(s.Lang, st, sortCode, page, res, sum, ex))
}

func sameStatus(a, b *apiclient.Status) bool {
	if a == nil || b == nil {
		return a == nil && b == nil
	}
	return *a == *b
}

// showListFromMemory — «Дневник» с главной: список в том виде, в каком пользователь его оставил (вкладка, сортировка, жанр).
func (b *Bot) showListFromMemory(ctx context.Context, s *botmw.Session, cur msgRef, media apiclient.MediaType) {
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	code, sortCode := "a", "r"
	if v, err := b.listMemory(ctx, s, media); err == nil && v != nil {
		if v.Status != nil {
			code = statusCode(string(*v.Status))
		}
		if v.Sort == apiclient.Name {
			sortCode = "n"
		}
	}
	b.showList(ctx, s, cur, inSection(media, code), sortCode, 1)
}

// applyListView запоминает вид списка и показывает его первую страницу в этой вкладке и сортировке.
func (b *Bot) applyListView(ctx context.Context, s *botmw.Session, cur msgRef, media apiclient.MediaType, v apiclient.ListView) string {
	if err := b.rememberList(ctx, s, media, v); err != nil {
		return i18n.T(s.Lang, "diary.source_busy")
	}
	code, sortCode := "a", "r"
	if v.Status != nil {
		code = statusCode(string(*v.Status))
	}
	if v.Sort == apiclient.Name {
		sortCode = "n"
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.showList(ctx, s, cur, inSection(media, code), sortCode, 1)
	return ""
}

// setListGenre запоминает жанр (0 — все жанры); остальное в виде списка не меняется.
func (b *Bot) setListGenre(ctx context.Context, s *botmw.Session, cur msgRef, media apiclient.MediaType, genre int64) string {
	v, err := b.listMemory(ctx, s, media)
	if err != nil || v == nil {
		return i18n.T(s.Lang, "diary.source_busy")
	}
	next := apiclient.ListView{Status: v.Status, Sort: v.Sort, Rating: v.Rating}
	if genre > 0 {
		next.GenreId = &genre
	}
	return b.applyListView(ctx, s, cur, media, next)
}

// setListRating запоминает фильтр по своей оценке (0 — любые); остальное в виде списка не меняется.
func (b *Bot) setListRating(ctx context.Context, s *botmw.Session, cur msgRef, media apiclient.MediaType, rating int64) string {
	v, err := b.listMemory(ctx, s, media)
	if err != nil || v == nil {
		return i18n.T(s.Lang, "diary.source_busy")
	}
	next := apiclient.ListView{Status: v.Status, Sort: v.Sort, GenreId: v.GenreId}
	if rating > 0 {
		r := int32(rating)
		next.Rating = &r
	}
	return b.applyListView(ctx, s, cur, media, next)
}

// drillList — переход из статистики в список: чистый вид (все статусы, по недавним) с одним фильтром: жанр (`g`), оценка (`r`) или статус (`s`).
func (b *Bot) drillList(ctx context.Context, s *botmw.Session, cur msgRef, kind, value string) string {
	v := apiclient.ListView{Sort: apiclient.Recent}
	media, kind := sectionOf(kind)
	switch kind {
	case "g":
		id, err := strconv.ParseInt(value, 10, 64)
		if err != nil || id <= 0 {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		v.GenreId = &id
	case "r":
		n, err := strconv.Atoi(value)
		if err != nil || n < 1 || n > 10 {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		r := int32(n)
		v.Rating = &r
	case "s":
		name, ok := statusCodes[value]
		if !ok || name == "" {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		st := apiclient.Status(name)
		v.Status = &st
	default:
		return i18n.T(s.Lang, "diary.stale_button")
	}
	return b.applyListView(ctx, s, cur, media, v)
}

// routeList выполняет кнопки группы «вкладки, фильтры списка дневника и статистика»; ok=false — это кнопка другой группы.
func (b *Bot) routeList(ctx context.Context, s *botmw.Session, cur msgRef, cb callback) (toast string, ok bool) {
	switch cb.Action {
	case actList:
		page, ok := cb.Int(2)
		if _, _, known := listCode(cb.Arg(0)); !known || !ok || (cb.Arg(1) != "r" && cb.Arg(1) != "n") {
			return staleToast(s), true
		}
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.showList(ctx, s, cur, cb.Arg(0), cb.Arg(1), page)
	case actListMem:
		b.showListFromMemory(ctx, s, cur, anime)
	case actMangaMem:
		b.showListFromMemory(ctx, s, cur, manga)
	case actListRating:
		n, ok := cb.Int(0)
		if !ok || n < 0 || n > 10 {
			return staleToast(s), true
		}
		media, _ := sectionOf(cb.Arg(1))
		return b.setListRating(ctx, s, cur, media, int64(n)), true
	case actStatsDrill:
		return b.drillList(ctx, s, cur, cb.Arg(0), cb.Arg(1)), true
	case actStatsView:
		if !validStatsPeriod(cb.Arg(0)) || !validStatsSection(cb.Arg(1)) {
			return staleToast(s), true
		}
		b.showStats(ctx, s, cur, cb.Arg(0), cb.Arg(1))
	case actListGenre:
		g, ok := cb.Int(0)
		if !ok || g < 0 {
			return staleToast(s), true
		}
		media, _ := sectionOf(cb.Arg(1))
		return b.setListGenre(ctx, s, cur, media, int64(g)), true
	case actStats:
		if !validStatsPeriod(cb.Arg(0)) {
			return staleToast(s), true
		}
		b.showStats(ctx, s, cur, cb.Arg(0), "o")
	default:
		return "", false
	}
	return "", true
}
