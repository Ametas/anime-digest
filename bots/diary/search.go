package main

import (
	"context"
	"crypto/rand"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

func (b *Bot) askSearch(ctx context.Context, s *botmw.Session, cur msgRef) {
	ref := b.render(ctx, s, cur, searchPromptView(s.Lang))
	_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmSearch, MsgID: ref.ID})
}

// minSearchRunes — короче запрос API отклоняет («нужно хотя бы 2 символа»), экран ожидания для него не нужен.
const minSearchRunes = 2

// newSID — короткий идентификатор поиска для callback_data (5 символов).
var newSID = func() string {
	const alphabet = "abcdefghijklmnopqrstuvwxyz0123456789"
	buf := make([]byte, 5)
	if _, err := rand.Read(buf); err != nil {
		return strconv.FormatInt(time.Now().UnixNano()%1e9, 36)
	}
	for i := range buf {
		buf[i] = alphabet[int(buf[i])%len(alphabet)]
	}
	return string(buf)
}

// sources — источники живого поиска, доступные пользователю (их задаёт API по политике допуска, бот ничего не зашивает), и источник
// по умолчанию. Пустой список (или недоступный API источников) — живого поиска нет, остаётся каталог.
func (b *Bot) sources(ctx context.Context) ([]apiclient.SourceInfo, string) {
	list, err := b.api.SearchSources(ctx)
	if err != nil || list == nil || len(list.Sources) == 0 {
		if err != nil {
			b.log.Warn("cannot read the search sources, using the local catalog", "err", err)
		}
		return nil, ""
	}
	def := ""
	if list.DefaultSource != nil {
		def = *list.DefaultSource
	}
	return list.Sources, def
}

func hasSource(list []apiclient.SourceInfo, code string) bool {
	for _, s := range list {
		if s.Code == code {
			return true
		}
	}
	return false
}

// runSearch начинает поиск: сначала экран ожидания «Ищу…» (источник отвечает не мгновенно — без него бот выглядел бы зависшим), затем в том же
// сообщении результаты. Источник новому запросу не называем: API сам ищет в каталоге, а если там пусто — в источнике по умолчанию.
func (b *Bot) runSearch(ctx context.Context, s *botmw.Session, cur msgRef, query string) {
	prev, _, _ := b.store.Search(ctx, s.TelegramID)
	st := SearchState{ID: newSID(), Query: query, Mode: prev.Mode}
	if prev.Section() == manga && b.mangaOn(ctx) { // раздел, как и режим, сохраняется от прошлого поиска
		st.Media = string(manga)
	}
	_ = b.store.SetSearch(ctx, s.TelegramID, st)
	tabs := b.searchTabs(ctx, s.Lang, st.Section())
	if utf8.RuneCountInString(strings.TrimSpace(query)) >= minSearchRunes {
		if ref := b.render(ctx, s, cur, waitView(s, st, tabs, b.mangaOn(ctx))); ref.ID != 0 {
			cur = ref
		}
	}
	b.navEnter(ctx, s, cbData(actSearchPg, st.ID, "1")) // «Назад» с карточки результата вернёт на эту страницу поиска
	b.search(ctx, s, cur, tabs, st, 1)
}

// activeSource — источник, в котором идёт поиск: выбранный пользователем, если он ещё допущен, иначе источник по умолчанию от API.
func activeSource(sources []apiclient.SourceInfo, def, want string) string {
	if hasSource(sources, want) {
		return want
	}
	if hasSource(sources, def) {
		return def
	}
	return sources[0].Code
}

// waitView — экран ожидания поиска: таблица с запросом и «Ищу…», кнопки источников и режима остаются (их не убираем, пока идёт запрос).
func waitView(s *botmw.Session, st SearchState, tabs []apiclient.SourceInfo, sections bool) View {
	return searchScreenView(searchScreen{
		Lang: s.Lang, Query: st.Query, SID: st.ID, Sources: tabs, Active: st.Source, Mode: st.Mode, Page: st.Page(st.Source), Waiting: true,
		Media: st.Section(), Sections: sections,
	})
}

// showSearchPage показывает страницу текущего поиска. sid — из кнопки (пустой у кнопок прежних экранов): если поиск уже другой,
// кнопка устарела. page 0 — страница, на которой пользователь остановился в этом источнике.
func (b *Bot) showSearchPage(ctx context.Context, s *botmw.Session, cur msgRef, sid string, page int) {
	st, ok, _ := b.store.Search(ctx, s.TelegramID)
	if !ok || (sid != "" && sid != st.ID) {
		b.render(ctx, s, cur, searchExpiredView(s.Lang))
		_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmSearch, MsgID: cur.ID})
		return
	}
	tabs := b.searchTabs(ctx, s.Lang, st.Section())
	if st.Source != "" {
		st.Source = activeSource(tabs, catalogSource, st.Source) // источник вышел из допуска: возвращаемся в каталог
	}
	if page <= 0 {
		page = st.Page(st.Source)
	}
	st = st.WithPage(st.Source, page)
	_ = b.store.SetSearch(ctx, s.TelegramID, st)
	b.search(ctx, s, cur, tabs, st, page)
}

// search запрашивает страницу и рисует ответ, в том числе сбой. Пустой st.Source — ответа ещё не было: где
// искать, решает API, а где нашлось, говорит его ответ.
func (b *Bot) search(ctx context.Context, s *botmw.Session, cur msgRef, tabs []apiclient.SourceInfo, st SearchState, page int) {
	res, err := b.api.SearchSource(ctx, st.Section(), st.Source, st.Query, int64(page), perPage, effectiveMode(tabs, st.Source, st.Mode) == modeFranchises)
	if err != nil {
		if apiclient.IsCode(err, "invalid_payload") {
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.search_short"), row(btn(i18n.T(s.Lang, "diary.btn_search"), actSearchAsk))))
			return
		}
		if _, isAPI := apiclient.AsAPIError(err); isAPI {
			b.render(ctx, s, cur, b.failView(s, err, ""))
			return
		}
		// Ответа от API нет вовсе (таймаут, обрыв): для человека это «источник сейчас недоступен, можно повторить», а не общая ошибка.
		b.log.Warn("search got no answer", "source", st.Source, "request_id", s.RequestID)
		res = &apiclient.SourceSearchPage{Source: st.Source, Status: apiclient.SearchStatusUnavailable, Retryable: true, Page: int64(page)}
	}
	// Пока шёл запрос, пользователь мог нажать другой источник, режим или страницу (кнопки на экране ожидания остаются): устаревший ответ
	// не должен затереть более свежий экран.
	if now, ok, _ := b.store.Search(ctx, s.TelegramID); ok && (now.ID != st.ID || now.Source != st.Source || now.Mode != st.Mode || now.Media != st.Media || now.Page(st.Source) != page) {
		return
	}
	if res.Source != st.Source {
		st = st.WithPage(res.Source, page)
		st.Source = res.Source
		_ = b.store.SetSearch(ctx, s.TelegramID, st)
	}
	b.render(ctx, s, cur, searchScreenView(searchScreen{
		Lang: s.Lang, Query: st.Query, SID: st.ID, Sources: tabs, Active: st.Source, Mode: st.Mode, Page: page, Result: res,
		Media: st.Section(), Sections: b.mangaOn(ctx),
	}))
}

// switchSource переключает источник поиска: запрос и страницы других источников сохраняются.
func (b *Bot) switchSource(ctx context.Context, s *botmw.Session, cur msgRef, sid, code string) string {
	st, ok, _ := b.store.Search(ctx, s.TelegramID)
	if !ok || sid != st.ID {
		b.render(ctx, s, cur, searchExpiredView(s.Lang))
		_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmSearch, MsgID: cur.ID})
		return ""
	}
	tabs := b.searchTabs(ctx, s.Lang, st.Section())
	if !hasSource(tabs, code) {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	st.Source = code
	_ = b.store.SetSearch(ctx, s.TelegramID, st)
	if ref := b.render(ctx, s, cur, waitView(s, st, tabs, b.mangaOn(ctx))); ref.ID != 0 {
		cur = ref
	}
	b.showSearchPage(ctx, s, cur, sid, 0)
	return ""
}

// switchMedia переключает раздел поиска «Аниме / Манга»: запрос тот же, источник и страницы — заново (у разделов они свои).
func (b *Bot) switchMedia(ctx context.Context, s *botmw.Session, cur msgRef, sid, code string) string {
	st, ok, _ := b.store.Search(ctx, s.TelegramID)
	if !ok || sid != st.ID {
		b.render(ctx, s, cur, searchExpiredView(s.Lang))
		_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmSearch, MsgID: cur.ID})
		return ""
	}
	media, tab := sectionOf(code)
	if tab != "a" || (media == manga && !b.mangaOn(ctx)) {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	if st.Section() == media {
		return "" // уже выбран: перерисовывать нечего
	}
	st.Media, st.Source, st.Pages = "", "", nil
	if media == manga {
		st.Media = string(manga)
	}
	_ = b.store.SetSearch(ctx, s.TelegramID, st)
	if ref := b.render(ctx, s, cur, waitView(s, st, b.searchTabs(ctx, s.Lang, media), true)); ref.ID != 0 {
		cur = ref
	}
	b.showSearchPage(ctx, s, cur, sid, 0)
	return ""
}

// switchMode переключает режим выдачи «по тайтлам / по франшизам»: запрос, источник и страница сохраняются.
func (b *Bot) switchMode(ctx context.Context, s *botmw.Session, cur msgRef, sid, mode string) string {
	st, ok, _ := b.store.Search(ctx, s.TelegramID)
	if !ok || sid != st.ID {
		b.render(ctx, s, cur, searchExpiredView(s.Lang))
		_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmSearch, MsgID: cur.ID})
		return ""
	}
	tabs := b.searchTabs(ctx, s.Lang, st.Section())
	if (mode != modeTitles && mode != modeFranchises) || (mode == modeFranchises && !supportsFranchises(tabs, st.Source)) {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	if effectiveMode(tabs, st.Source, st.Mode) == mode {
		return "" // уже выбран: перерисовывать нечего
	}
	st.Mode = mode
	_ = b.store.SetSearch(ctx, s.TelegramID, st)
	if ref := b.render(ctx, s, cur, waitView(s, st, tabs, b.mangaOn(ctx))); ref.ID != 0 {
		cur = ref
	}
	b.showSearchPage(ctx, s, cur, sid, 0)
	return ""
}

// routeSearch выполняет кнопки группы «поиск: страницы, источники, режим»; ok=false — это кнопка другой группы.
func (b *Bot) routeSearch(ctx context.Context, s *botmw.Session, cur msgRef, cb callback) (toast string, ok bool) {
	switch cb.Action {
	case actSearchAsk:
		b.askSearch(ctx, s, cur)
	case actSearchPg:
		page, _ := cb.Int(1)
		b.showSearchPage(ctx, s, cur, cb.Arg(0), max(page, 1))
	case actSourceSw:
		return b.switchSource(ctx, s, cur, cb.Arg(0), cb.Arg(1)), true
	case actSearchMedia:
		return b.switchMedia(ctx, s, cur, cb.Arg(0), cb.Arg(1)), true
	case actSearchMode:
		return b.switchMode(ctx, s, cur, cb.Arg(0), cb.Arg(1)), true
	default:
		return "", false
	}
	return "", true
}
