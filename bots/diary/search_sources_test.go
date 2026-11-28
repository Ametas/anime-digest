package main

import (
	"context"
	"strings"
	"testing"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

func src(code, name string) apiclient.SourceInfo {
	return apiclient.SourceInfo{Code: code, Name: name, Policy: "confirmed", PageSize: 8, Images: true, StoreOnAdd: true}
}

func hit(source, id, name string) apiclient.SourceHit {
	return apiclient.SourceHit{Source: source, ExternalId: id, DisplayName: name, Names: []apiclient.HitName{{Name: name, Kind: "orig"}}, CanAdd: true}
}

func okPage(source string, page int64, hasMore bool, hits ...apiclient.SourceHit) *apiclient.SourceSearchPage {
	return &apiclient.SourceSearchPage{Source: source, Status: apiclient.Ok, Page: page, HasMore: hasMore, Items: hits}
}

// twoSources — бот с двумя допущенными источниками и ответами по каждому.
func twoSources() *testBot {
	b := newTestBot()
	b.api.sources = &apiclient.SourceList{
		Sources:       []apiclient.SourceInfo{src("shikimori", "Shikimori"), src("anilist", "AniList")},
		DefaultSource: p("shikimori"),
	}
	b.api.sourceRes = map[string]*apiclient.SourceSearchPage{
		"shikimori": okPage("shikimori", 1, true, hit("shikimori", "52299", "Поднятие уровня")),
		"anilist":   okPage("anilist", 1, false, hit("anilist", "151807", "Ore dake Level Up na Ken")),
	}
	return b
}

func lastKeyboard(b *testBot) [][]models.InlineKeyboardButton {
	for i := len(b.tg.edits) - 1; i >= 0; i-- {
		if m, ok := b.tg.edits[i].ReplyMarkup.(*models.InlineKeyboardMarkup); ok && m != nil {
			return m.InlineKeyboard
		}
	}
	return nil
}

func buttonByText(rows [][]models.InlineKeyboardButton, text string) (models.InlineKeyboardButton, bool) {
	for _, r := range rows {
		for _, bt := range r {
			if strings.Contains(bt.Text, text) {
				return bt, true
			}
		}
	}
	return models.InlineKeyboardButton{}, false
}

func searchState(b *testBot) SearchState {
	st, _, _ := b.store.Search(context.Background(), testUser)
	return st
}

func TestSearchGoesToTheDefaultSourceTheApiNamedAndKeepsTheStateShort(t *testing.T) {
	b := twoSources()
	b.press("sq", 50, false)
	b.say("поднятие уровня")
	if got := b.api.sourceCalls; len(got) != 1 || got[0] != (sourceCall{"shikimori", "поднятие уровня", 1}) {
		t.Fatalf("запрос ушёл в источник по умолчанию: %+v", got)
	}
	if b.api.called("Search") != 0 {
		t.Error("локальный поиск не вызывается, когда есть допущенные источники")
	}
	st := searchState(b)
	if st.Query != "поднятие уровня" || st.Source != "shikimori" || len(st.ID) != 5 {
		t.Fatalf("состояние поиска: %+v", st)
	}
	rows := lastKeyboard(b)
	// источники — кнопки, активный выделен цветом, а не значком
	sh, ok1 := buttonByText(rows, "Shikimori")
	al, ok2 := buttonByText(rows, "AniList")
	if !ok1 || !ok2 || sh.Style != "primary" || al.Style != "" {
		t.Fatalf("кнопки источников: %+v %+v", sh, al)
	}
	if strings.Contains(sh.Text, "✓") || sh.CallbackData != "sx:"+st.ID+":shikimori" {
		t.Errorf("данные кнопки источника: %+v", sh)
	}
}

func TestSwitchingTheSourceKeepsTheQueryAndEachSourceKeepsItsOwnPage(t *testing.T) {
	b := twoSources()
	b.say("solo")
	st := searchState(b)
	// страница 2 в Shikimori
	b.press("sp:"+st.ID+":2", 50, false)
	if got := b.api.sourceCalls[len(b.api.sourceCalls)-1]; got != (sourceCall{"shikimori", "solo", 2}) {
		t.Fatalf("страница 2 в Shikimori: %+v", got)
	}
	// переключение на AniList: тот же запрос, своя страница (1)
	b.press("sx:"+st.ID+":anilist", 50, false)
	if got := b.api.sourceCalls[len(b.api.sourceCalls)-1]; got != (sourceCall{"anilist", "solo", 1}) {
		t.Fatalf("AniList с первой страницы и тем же запросом: %+v", got)
	}
	if s := searchState(b); s.Source != "anilist" || s.Query != "solo" || s.ID != st.ID {
		t.Fatalf("состояние после переключения: %+v", s)
	}
	al, _ := buttonByText(lastKeyboard(b), "AniList")
	if al.Style != "primary" {
		t.Errorf("активный источник теперь AniList: %+v", al)
	}
	// назад в Shikimori: запомненная страница 2
	b.press("sx:"+st.ID+":shikimori", 50, false)
	if got := b.api.sourceCalls[len(b.api.sourceCalls)-1]; got != (sourceCall{"shikimori", "solo", 2}) {
		t.Fatalf("Shikimori вернулся на страницу 2: %+v", got)
	}
	// новый запрос начинает со страниц с первой, выбранный источник сохраняется, sid новый
	b.say("naruto")
	n := searchState(b)
	if n.Query != "naruto" || n.Source != "shikimori" || n.ID == st.ID || n.Page("shikimori") != 1 {
		t.Fatalf("новый запрос: %+v", n)
	}
}

func TestPressesOnAnOldScreenAndExpiredStateAskToSearchAgain(t *testing.T) {
	b := twoSources()
	b.say("solo")
	old := searchState(b).ID
	b.say("naruto") // новый поиск: sid другой
	calls := len(b.api.sourceCalls)
	b.press("sx:"+old+":anilist", 50, false)
	b.press("sp:"+old+":2", 50, false)
	if len(b.api.sourceCalls) != calls {
		t.Fatalf("кнопки старого экрана не доходят до источника: %+v", b.api.sourceCalls[calls:])
	}
	if !strings.Contains(b.tg.shownText(), "Поиск устарел") {
		t.Errorf("штатное сообщение «повторите запрос»: %q", b.tg.shownText())
	}
	if searchState(b).Source == "anilist" {
		t.Error("устаревшая кнопка не меняет состояние")
	}
	// состояние истекло (TTL в Redis): та же реакция, а не ошибка
	b.store.q = map[int64]SearchState{}
	b.press("sp:"+old+":2", 50, false)
	b.press("sp:2", 50, false) // кнопка прежнего экрана без sid
	if len(b.api.sourceCalls) != calls {
		t.Error("без состояния запросов к источнику нет")
	}
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != fsmSearch {
		t.Errorf("после истечения бот ждёт новый запрос: %+v", fsm)
	}
}

func TestSourcesComeFromTheApiNotFromTheCode(t *testing.T) {
	b := newTestBot()
	b.api.sources = &apiclient.SourceList{Sources: []apiclient.SourceInfo{src("kitsu", "Kitsu"), src("mal", "MyAnimeList")}, DefaultSource: p("mal")}
	b.api.sourceRes = map[string]*apiclient.SourceSearchPage{"mal": okPage("mal", 1, false, hit("mal", "1", "Cowboy Bebop"))}
	b.say("bebop")
	if got := b.api.sourceCalls[0]; got.Source != "mal" {
		t.Fatalf("источник по умолчанию назвал API: %+v", got)
	}
	if _, ok := buttonByText(lastKeyboard(b), "Kitsu"); !ok {
		t.Errorf("кнопки строятся из списка API: %+v", lastKeyboard(b))
	}
	// источник, который выбрал пользователь, вышел из допуска: берётся источник по умолчанию
	b.api.sources = &apiclient.SourceList{Sources: []apiclient.SourceInfo{src("shikimori", "Shikimori")}, DefaultSource: p("shikimori")}
	b.api.sourceRes["shikimori"] = okPage("shikimori", 1, false, hit("shikimori", "5", "X"))
	b.press("sp:"+searchState(b).ID+":1", 50, false)
	if got := b.api.sourceCalls[len(b.api.sourceCalls)-1]; got.Source != "shikimori" {
		t.Fatalf("выбранный источник больше не допущен: %+v", got)
	}
	// переключение на недопущенный источник отклоняется
	calls := len(b.api.sourceCalls)
	b.press("sx:"+searchState(b).ID+":mal", 50, false)
	if len(b.api.sourceCalls) != calls || searchState(b).Source != "shikimori" {
		t.Error("недопущенный источник выбрать нельзя")
	}
}

func TestWithoutAllowedSourcesTheLocalCatalogSearchStillWorks(t *testing.T) {
	b := newTestBot() // источников нет
	b.api.search = &apiclient.SearchPage{Items: []apiclient.SearchItem{{Id: 7, Name: "Атака титанов", ReleaseStatus: "released"}}}
	b.say("титаны")
	if b.api.called("Search") != 1 || b.api.called("SearchSource") != 0 {
		t.Fatalf("локальный поиск: %v", b.api.calls)
	}
	// и при ошибке списка источников — тоже
	b2 := newTestBot()
	b2.api.sourcesErr = errNet
	b2.api.search = b.api.search
	b2.say("титаны")
	if b2.api.called("Search") != 1 {
		t.Fatalf("недоступный список источников не ломает поиск: %v", b2.api.calls)
	}
}

func TestResultButtonsOpenKnownTitlesAndMarkOwnedOnesGreen(t *testing.T) {
	b := twoSources()
	known := hit("shikimori", "52299", "Известный")
	known.TitleId = p(int64(7))
	owned := hit("shikimori", "1", "В дневнике")
	owned.TitleId = p(int64(8))
	owned.InDiary = p(apiclient.Watching)
	fresh := hit("shikimori", "999999999999", "Новый")
	b.api.sourceRes["shikimori"] = okPage("shikimori", 1, false, known, owned, fresh)
	b.say("solo")
	rows := lastKeyboard(b)
	k, _ := buttonByText(rows, "Известный")
	o, _ := buttonByText(rows, "В дневнике")
	f, _ := buttonByText(rows, "Новый")
	if k.CallbackData != "t:7:s.1" || k.Style != "" {
		t.Errorf("тайтл из каталога открывает обычную карточку: %+v", k)
	}
	if o.Style != "success" || strings.Contains(o.Text, "✓") {
		t.Errorf("уже в дневнике — зелёная кнопка без галочки: %+v", o)
	}
	if f.CallbackData != "ts:shikimori:999999999999:s.1" {
		t.Errorf("результат, которого нет в каталоге: %+v", f)
	}
	for _, r := range rows {
		for _, bt := range r {
			if len(bt.CallbackData) > maxCallbackData {
				t.Errorf("callback_data длиннее 64 байт: %q", bt.CallbackData)
			}
		}
	}
	// кнопка результата вне каталога открывает карточку источника по его идентификатору
	b.api.srcCard = sourceCard(true, nil)
	b.press(f.CallbackData, 50, false)
	if got := b.api.srcCardReqs; len(got) != 1 || got[0] != [2]string{"shikimori", "999999999999"} {
		t.Errorf("карточка источника: %+v", got)
	}
}

// ---------- слой отображения: чистая функция, все состояния ----------

func screen(res *apiclient.SourceSearchPage) searchScreen {
	return searchScreen{
		Lang: "ru", Query: "solo", SID: "ab12c", Page: 1, Active: "shikimori", Result: res,
		Sources: []apiclient.SourceInfo{src("shikimori", "Shikimori"), src("anilist", "AniList")},
	}
}

func screenButtons(v View) []Button {
	var out []Button
	for _, rows := range [][][]Button{v.Inline, v.Rows} {
		for _, r := range rows {
			out = append(out, r...)
		}
	}
	return out
}

func TestSearchScreenStatesAndCallbackLimits(t *testing.T) {
	long := hit("anilibria", strings.Repeat("9", 20), strings.Repeat("Очень длинное название ", 5))
	long.Kind = p("tv")
	long.Year = p(int32(2024))
	attr := &apiclient.Attribution{Text: p("Data: Shikimori"), Url: p("https://shikimori.io")}
	cases := map[string]struct {
		res   *apiclient.SourceSearchPage
		text  string
		retry bool
		items int
	}{
		"results":                   {&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.Ok, HasMore: true, Page: 1, Items: []apiclient.SourceHit{long}}, "Результаты по запросу", false, 1},
		"empty":                     {&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.Empty, Page: 1}, "ничего не нашлось", false, 0},
		"unavailable":               {&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.Unavailable, Retryable: true, Page: 1}, "недоступен", true, 0},
		"unavailable not retryable": {&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.Unavailable, Page: 1}, "недоступен", false, 0},
		"rate limited":              {&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.RateLimited, Retryable: true, RetryAfterSecs: p(int64(7)), Page: 1}, "через 7 с", true, 0},
		"attribution":               {&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.Ok, Page: 1, Attribution: attr, Items: []apiclient.SourceHit{long}}, "Data: Shikimori", false, 1},
	}
	for name, c := range cases {
		v := searchScreenView(screen(c.res))
		if !strings.Contains(v.Text, c.text) {
			t.Errorf("%s: текст %q не содержит %q", name, v.Text, c.text)
		}
		retry := 0
		items := 0
		for _, bt := range screenButtons(v) {
			if len(bt.Data) > maxCallbackData {
				t.Errorf("%s: callback_data %d байт: %q", name, len(bt.Data), bt.Data)
			}
			if bt.Text == "Повторить" {
				retry++
			}
			if strings.HasPrefix(bt.Data, "ts:") || strings.HasPrefix(bt.Data, "t:") {
				items++
			}
		}
		if (retry == 1) != c.retry {
			t.Errorf("%s: кнопка повтора %d, ожидали %v", name, retry, c.retry)
		}
		if items != c.items {
			t.Errorf("%s: кнопок результатов %d, ожидали %d", name, items, c.items)
		}
		if !strings.Contains(v.Rich, "tg-button-row") || !strings.Contains(v.Rich, `style="primary"`) {
			t.Errorf("%s: источники внутри сообщения (rich), активный цветом: %s", name, v.Rich)
		}
	}
	// атрибуция с адресом даёт и ссылку
	v := searchScreenView(screen(cases["attribution"].res))
	var link bool
	for _, bt := range screenButtons(v) {
		link = link || bt.URL == "https://shikimori.io"
	}
	if !link {
		t.Error("атрибуция с адресом передаётся ссылкой")
	}
	// один источник — выбирать не из чего: ряда источников нет
	one := screen(cases["results"].res)
	one.Sources = one.Sources[:1]
	if v := searchScreenView(one); len(v.Inline) != 0 || strings.Contains(v.Rich, "tg-button-row") {
		t.Errorf("ряд источников при одном источнике: %+v", v.Inline)
	}
	// истёкший запрос
	if v := searchExpiredView("ru"); !strings.Contains(v.Text, "Поиск устарел") || len(v.Rows) == 0 {
		t.Errorf("экран истёкшего запроса: %+v", v)
	}
}

// ---------- M2: карточка результата и добавление из источника ----------

func sourceCard(canAdd bool, reason *string) *apiclient.SourceCard {
	return &apiclient.SourceCard{
		Source: "shikimori", SourceName: "Shikimori", ExternalId: "999", DisplayName: "Shingeki no Kyojin",
		Names: []apiclient.HitName{{Name: "Shingeki no Kyojin", Kind: "orig"}, {Name: "進撃の巨人", Kind: "synonym", Lang: p("ja")}},
		Kind:  p("tv"), Year: p(int32(2013)), EpisodesTotal: p(int32(25)), CanAdd: canAdd, CanAddReason: reason,
		ImageUrl: p("https://example.test/p.jpg"),
	}
}

func TestSourceCardOffersAddButtonsAndNeverWritesAnything(t *testing.T) {
	b := newTestBot()
	b.api.srcCard = sourceCard(true, nil)
	b.press("ts:shikimori:999:s.1", 50, false)
	if got := b.api.srcCardReqs; len(got) != 1 || got[0] != [2]string{"shikimori", "999"} {
		t.Fatalf("карточка запрошена у API: %+v", got)
	}
	if b.api.called("DiaryAddFromSource") != 0 || b.api.called("DiaryAdd") != 0 {
		t.Error("карточка ничего не добавляет")
	}
	shown := b.tg.shownText() + sprintMarkup(b.tg.sentOrEdited())
	for _, want := range []string{"as:shikimori:999:p:s.1", "as:shikimori:999:w:s.1"} {
		if !strings.Contains(shown, want) {
			t.Errorf("нет кнопки %s: %s", want, shown)
		}
	}
	v := sourceCardView("ru", sourceCard(true, nil), "s.1")
	for _, bt := range screenButtons(v) {
		if len(bt.Data) > maxCallbackData {
			t.Errorf("callback_data длиннее 64 байт: %q", bt.Data)
		}
	}
	// ключ постера: отрицательный, у разных результатов разный, у одного и того же стабильный
	k1, k2 := sourceCardKey("shikimori", "1"), sourceCardKey("shikimori", "2")
	if k1 >= 0 || k2 >= 0 || k1 == k2 || k1 != sourceCardKey("shikimori", "1") || sourceCardView("ru", sourceCard(true, nil), "s.1").TitleID >= 0 {
		t.Errorf("ключи постеров: %d %d", k1, k2)
	}
}

func TestSourceCardForATitleAlreadyInTheCatalogOpensTheOrdinaryCard(t *testing.T) {
	b := newTestBot()
	c := sourceCard(true, nil)
	c.TitleId = p(int64(7))
	b.api.srcCard = c
	b.api.card = cardFix(7, nil)
	b.press("ts:shikimori:999:s.1", 50, false)
	if b.api.called("Title") != 1 {
		t.Fatalf("обычная карточка каталога: %v", b.api.calls)
	}
}

func TestSourceCardTellsWhyAddingIsImpossibleAndShowsAttribution(t *testing.T) {
	c := sourceCard(false, p("store_on_add_disabled"))
	c.Attribution = &apiclient.Attribution{Text: p("Data: Shikimori")}
	v := sourceCardView("ru", c, "s.1")
	for _, bt := range screenButtons(v) {
		if strings.HasPrefix(bt.Data, "as:") {
			t.Fatalf("кнопки добавления нет, когда добавить нельзя: %+v", bt)
		}
	}
	text := shown(v)
	if !strings.Contains(text, "не позволяют сохранять") || !strings.Contains(text, "Data: Shikimori") {
		t.Errorf("причина и атрибуция в экране: %q", text)
	}
}

func TestAddingFromASourceSendsTheTargetStatusAndShowsTheAddedCard(t *testing.T) {
	b := newTestBot()
	b.api.srcAddRes = &apiclient.CreateResult{Created: true, Entry: *entryFix(7, apiclient.Watching, 0, p(int32(25)))}
	b.press("as:shikimori:999:w:s.1", 50, false)
	if got := b.api.srcAddReqs; len(got) != 1 || got[0].Source != "shikimori" || got[0].ExternalId != "999" || got[0].Status == nil || *got[0].Status != apiclient.Watching {
		t.Fatalf("запрос добавления: %+v", got)
	}
	if len(b.tg.answers) == 0 || b.tg.answers[len(b.tg.answers)-1] == "" {
		t.Errorf("подсказка «добавлено»: %v", b.tg.answers)
	}
	// после добавления — обычная карточка записи (кнопки по id тайтла)
	if !strings.Contains(b.tg.shownText()+sprintMarkup(b.tg.sentOrEdited()), "p:7:") && !strings.Contains(sprintMarkup(b.tg.sentOrEdited()), "dl:7:") {
		t.Errorf("карточка записи: %s", sprintMarkup(b.tg.sentOrEdited()))
	}
	// испорченные кнопки не доходят до API
	calls := b.api.called("DiaryAddFromSource")
	b.press("as:shikimori:999:x:s.1", 50, false)
	b.press("as::999:p:s.1", 50, false)
	if b.api.called("DiaryAddFromSource") != calls {
		t.Error("недопустимый статус и пустой источник отклоняются в боте")
	}
}

func TestSourceAddAndCardErrorsAreTreatedByTheirKind(t *testing.T) {
	cases := map[string]struct {
		err  error
		want string
	}{
		"cannot add": {problem("conflict", 409, nil), "нельзя добавить"},
		"busy":       {problem("source_unavailable", 503, nil), "занят или недоступен"},
		"rate limit": {problem("rate_limited", 429, nil), "занят или недоступен"},
	}
	for name, c := range cases {
		b := newTestBot()
		b.api.srcAddErr = c.err
		b.press("as:shikimori:999:p:s.1", 50, false)
		if got := strings.Join(b.tg.answers, "|"); !strings.Contains(got, c.want) {
			t.Errorf("%s: подсказка %q", name, got)
		}
	}
	// лимит тарифа — тот же экран, что и у обычного добавления
	b := newTestBot()
	b.api.srcAddErr = problem("limit_exceeded", 429, map[string]any{"limit": 10, "used": 10})
	b.press("as:shikimori:999:p:s.1", 50, false)
	if !strings.Contains(b.tg.shownText(), "Pro") && !strings.Contains(b.tg.shownText(), "лимит") {
		t.Errorf("экран лимита: %q", b.tg.shownText())
	}
	// карточка: тайтла нет у источника и источник занят — свои экраны, не общая ошибка
	b2 := newTestBot()
	b2.api.srcCardErr = problem("not_found", 404, nil)
	b2.press("ts:shikimori:999:s.1", 50, false)
	if !strings.Contains(b2.tg.shownText(), "больше нет у источника") {
		t.Errorf("тайтл пропал: %q", b2.tg.shownText())
	}
	b3 := newTestBot()
	b3.api.srcCardErr = problem("source_unavailable", 503, nil)
	b3.press("ts:shikimori:999:s.1", 50, false)
	if !strings.Contains(b3.tg.shownText(), "занят или недоступен") {
		t.Errorf("источник недоступен: %q", b3.tg.shownText())
	}
}

func TestNoAnswerFromTheApiShowsSourceUnavailableWithRetryNotAGenericError(t *testing.T) {
	b := twoSources()
	b.api.sourceErr = errNet // таймаут или обрыв: ответа от API нет
	b.say("solo")
	text, kb := b.tg.shownText(), sprintMarkup(b.tg.sentOrEdited())
	if !strings.Contains(text, "сейчас недоступен") || strings.Contains(text, "Не получилось выполнить действие") {
		t.Errorf("экран «источник недоступен»: %q", text)
	}
	st := searchState(b)
	if !strings.Contains(kb, "sp:"+st.ID+":1") || !strings.Contains(kb, "sx:"+st.ID+":anilist") {
		t.Errorf("есть повтор и можно переключить источник: %s", kb)
	}
	// после восстановления тот же повтор возвращает результаты
	b.api.sourceErr = nil
	b.press("sp:"+st.ID+":1", 50, false)
	if !strings.Contains(sprintMarkup(b.tg.sentOrEdited()), "Поднятие уровня") || !strings.Contains(b.tg.shownText(), "Результаты по запросу") {
		t.Errorf("после восстановления: %q", b.tg.shownText())
	}
}
