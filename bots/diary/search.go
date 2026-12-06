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
// по умолчанию. Пустой список (или недоступный API источников) — живого поиска нет, работает поиск по локальному каталогу.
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
// сообщении результаты. Новый запрос получает новый sid и страницы с первой; выбранный источник сохраняется.
func (b *Bot) runSearch(ctx context.Context, s *botmw.Session, cur msgRef, query string) {
	prev, _, _ := b.store.Search(ctx, s.TelegramID)
	st := SearchState{ID: newSID(), Query: query, Source: prev.Source, Mode: prev.Mode}
	_ = b.store.SetSearch(ctx, s.TelegramID, st)
	if utf8.RuneCountInString(strings.TrimSpace(query)) >= minSearchRunes {
		sources, def := b.sources(ctx)
		if ref := b.render(ctx, s, cur, b.waitView(s, st, sources, def)); ref.ID != 0 {
			cur = ref
		}
	}
	b.navEnter(ctx, s, cbData(actSearchPg, st.ID, "1")) // «Назад» с карточки результата вернёт на эту страницу поиска
	b.showSearchPage(ctx, s, cur, "", 0)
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
// Без источников (поиск по локальному каталогу) переключать нечего: обычная страница ожидания.
func (b *Bot) waitView(s *botmw.Session, st SearchState, sources []apiclient.SourceInfo, def string) View {
	if len(sources) == 0 {
		return searchWaitView(s.Lang, st.Query)
	}
	active := activeSource(sources, def, st.Source)
	return searchScreenView(searchScreen{
		Lang: s.Lang, Query: st.Query, SID: st.ID, Sources: sources, Active: active, Mode: st.Mode, Page: st.Page(active), Waiting: true,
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
	sources, def := b.sources(ctx)
	if len(sources) == 0 {
		b.showLocalSearchPage(ctx, s, cur, st.Query, max(page, 1))
		return
	}
	active := activeSource(sources, def, st.Source) // источник вышел из допуска или не выбран: берём тот, что назвал API
	if page <= 0 {
		page = st.Page(active)
	}
	st.Source = active
	st = st.WithPage(active, page)
	_ = b.store.SetSearch(ctx, s.TelegramID, st)

	res, err := b.api.SearchSource(ctx, active, st.Query, int64(page), perPage, effectiveMode(sources, active, st.Mode) == modeFranchises)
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
		b.log.Warn("source search got no answer", "source", active, "request_id", s.RequestID)
		res = &apiclient.SourceSearchPage{Source: active, Status: apiclient.SearchStatusUnavailable, Retryable: true, Page: int64(page)}
	}
	// Пока шёл запрос, пользователь мог нажать другой источник, режим или страницу (кнопки на экране ожидания остаются): устаревший ответ
	// не должен затереть более свежий экран.
	if now, ok, _ := b.store.Search(ctx, s.TelegramID); ok && (now.ID != st.ID || now.Source != active || now.Mode != st.Mode || now.Page(active) != page) {
		return
	}
	b.render(ctx, s, cur, searchScreenView(searchScreen{
		Lang: s.Lang, Query: st.Query, SID: st.ID, Sources: sources, Active: active, Mode: st.Mode, Page: page, Result: res,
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
	sources, _ := b.sources(ctx)
	if !hasSource(sources, code) {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	st.Source = code
	_ = b.store.SetSearch(ctx, s.TelegramID, st)
	if ref := b.render(ctx, s, cur, b.waitView(s, st, sources, code)); ref.ID != 0 {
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
	sources, def := b.sources(ctx)
	active := ""
	if len(sources) > 0 {
		active = activeSource(sources, def, st.Source)
	}
	if (mode != modeTitles && mode != modeFranchises) || (mode == modeFranchises && !supportsFranchises(sources, active)) {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	if effectiveMode(sources, active, st.Mode) == mode {
		return "" // уже выбран: перерисовывать нечего
	}
	st.Mode = mode
	_ = b.store.SetSearch(ctx, s.TelegramID, st)
	if ref := b.render(ctx, s, cur, b.waitView(s, st, sources, def)); ref.ID != 0 {
		cur = ref
	}
	b.showSearchPage(ctx, s, cur, sid, 0)
	return ""
}

// showLocalSearchPage — поиск по локальному каталогу: запасной путь, когда допущенных источников нет.
func (b *Bot) showLocalSearchPage(ctx context.Context, s *botmw.Session, cur msgRef, q string, page int) {
	res, err := b.api.Search(ctx, q, perPage, int64((page-1)*perPage))
	if err != nil {
		if apiclient.IsCode(err, "invalid_payload") {
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.search_short"), row(btn(i18n.T(s.Lang, "diary.btn_search"), actSearchAsk))))
			return
		}
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, searchResultsView(s.Lang, q, res, page))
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
	case actSearchMode:
		return b.switchMode(ctx, s, cur, cb.Arg(0), cb.Arg(1)), true
	default:
		return "", false
	}
	return "", true
}
