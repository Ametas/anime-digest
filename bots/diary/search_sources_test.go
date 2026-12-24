package main

import (
	"context"
	"strconv"
	"strings"
	"testing"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/spa"
)

func src(code, name string) apiclient.SourceInfo {
	return apiclient.SourceInfo{Code: code, Name: name, Policy: "confirmed", PageSize: 8, Images: true, StoreOnAdd: true}
}

func hit(source, id, name string) apiclient.SourceHit {
	return apiclient.SourceHit{Source: source, ExternalId: id, DisplayName: name, Names: []apiclient.HitName{{Name: name, Kind: "orig"}}, CanAdd: true}
}

func okPage(source string, page int64, hasMore bool, hits ...apiclient.SourceHit) *apiclient.SourceSearchPage {
	return &apiclient.SourceSearchPage{Source: source, Status: apiclient.SearchStatusOk, Page: page, HasMore: hasMore, Items: hits}
}

// catalogView — экран результатов из каталога; хиты каталога открывают карточку тайтла по его id.
func catalogView(query string, page int, hasMore bool, hits ...apiclient.SourceHit) View {
	res := okPage(catalogSource, int64(page), hasMore, hits...)
	if len(hits) == 0 {
		res.Status = apiclient.SearchStatusEmpty
	}
	return searchScreenView(searchScreen{
		Lang: "ru", Query: query, SID: "ab12c", Sources: []apiclient.SourceInfo{src(catalogSource, "Каталог")}, Active: catalogSource, Mode: modeTitles, Page: page, Result: res,
	})
}

func catalogHit(id int64, name string) apiclient.SourceHit {
	h := hit(catalogSource, strconv.FormatInt(id, 10), name)
	h.TitleId = &id
	return h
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
	if b.api.called("Search") != 1 {
		t.Error("сначала спрашивают каталог: он пуст, поэтому запрос ушёл дальше")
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
	if searchState(b).Source != catalogSource {
		t.Fatalf("выбранный источник больше не допущен: возвращаемся в каталог: %+v", searchState(b))
	}
	// переключение на недопущенный источник отклоняется
	calls := len(b.api.sourceCalls)
	b.press("sx:"+searchState(b).ID+":mal", 50, false)
	if len(b.api.sourceCalls) != calls || searchState(b).Source != catalogSource {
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

func TestTheCatalogAnswersFirstAndTheSourcesStayOneTapAway(t *testing.T) {
	b := twoSources()
	b.api.search = &apiclient.SearchPage{Items: []apiclient.SearchItem{{Id: 7, Name: "Атака титанов", ReleaseStatus: "released"}}}
	b.say("титаны")
	if len(b.api.sourceCalls) != 0 {
		t.Fatalf("нашлось в каталоге, чужой источник не нужен: %+v", b.api.sourceCalls)
	}
	st := searchState(b)
	kb := lastKB(b)
	if !strings.Contains(kb, "Каталог|sx:"+st.ID+":catalog|primary") || !strings.Contains(kb, "Атака титанов|t:7:s.1|") {
		t.Fatalf("вкладка каталога активна, тайтл открывает свою карточку: %s", kb)
	}
	b.press("sx:"+st.ID+":anilist", 50, false)
	if got := b.api.sourceCalls; len(got) != 1 || got[0].Source != "anilist" {
		t.Fatalf("источник по кнопке: %+v", got)
	}
	// новый запрос снова начинает с каталога; пустой каталог, выбранный кнопкой, никуда не перебрасывает
	b.say("эхо")
	if searchState(b).Source != catalogSource {
		t.Errorf("новый запрос: %+v", searchState(b))
	}
	b.api.search = nil
	calls := len(b.api.sourceCalls)
	b.press("sx:"+searchState(b).ID+":catalog", 50, false)
	if len(b.api.sourceCalls) != calls || !strings.Contains(b.tg.shownText(), "ничего не нашлось") {
		t.Errorf("каталог выбран явно: %q", b.tg.shownText())
	}
}

func TestACatalogFranchiseOpensItsOwnScreen(t *testing.T) {
	g := apiclient.FranchiseGroup{GroupKey: p("catalog:12"), FranchiseId: p(int64(12)), Name: "Атака титанов", Titles: 3, Source: catalogSource, ExternalId: "7", TitleId: p(int64(7))}
	if bt := groupButton("ru", g, 2); bt.Data != "fv:12:s.2" || !strings.HasSuffix(bt.Text, "· франшиза") {
		t.Errorf("франшиза каталога: %+v", bt)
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
	for _, rows := range [][][]Button{v.Inline, v.ClassicOnly, v.Rows} {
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
		"results":                   {&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.SearchStatusOk, HasMore: true, Page: 1, Items: []apiclient.SourceHit{long}}, "solo", false, 1},
		"empty":                     {&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.SearchStatusEmpty, Page: 1}, "ничего не нашлось", false, 0},
		"unavailable":               {&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.SearchStatusUnavailable, Retryable: true, Page: 1}, "недоступен", true, 0},
		"unavailable not retryable": {&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.SearchStatusUnavailable, Page: 1}, "недоступен", false, 0},
		"rate limited":              {&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.SearchStatusRateLimited, Retryable: true, RetryAfterSecs: p(int64(7)), Page: 1}, "через 7 с", true, 0},
		"attribution":               {&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.SearchStatusOk, Page: 1, Attribution: attr, Items: []apiclient.SourceHit{long}}, "Data: Shikimori", false, 1},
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
			if bt.Text == ":refresh: Повторить" {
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
	if v := searchScreenView(one); len(v.Inline) != 0 || strings.Contains(v.Rich, "sx:") || strings.Contains(v.Rich, "<hr>") {
		t.Errorf("ряд источников (и разделитель перед ним) при одном источнике: %+v %s", v.Inline, v.Rich)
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
	if !strings.Contains(kb, "sp:"+st.ID+":1") || !strings.Contains(kb, "sx:"+st.ID+":anilist") || st.Source != "" {
		t.Errorf("есть повтор и можно переключить источник: %s", kb)
	}
	// после восстановления тот же повтор возвращает результаты: в каталоге пусто, и API снова сам идёт в источник
	b.api.sourceErr = nil
	b.press("sp:"+st.ID+":1", 50, false)
	if !strings.Contains(sprintMarkup(b.tg.sentOrEdited()), "Поднятие уровня") || !strings.Contains(b.tg.shownText(), "solo") {
		t.Errorf("после восстановления: %q", b.tg.shownText())
	}
}

// ---------- раскладка: таблица, кнопки внутри сообщения, страницы ----------

func franchiseSource(code, name string) apiclient.SourceInfo {
	s := src(code, name)
	s.Capabilities.Franchises = true
	return s
}

// franchiseBot — бот, у которого Shikimori отдаёт франшизы, а AniList нет.
func franchiseBot() *testBot {
	b := twoSources()
	b.api.sources.Sources[0] = franchiseSource("shikimori", "Shikimori")
	key := "shikimori:franchise-a"
	sa1, sa2 := hit("shikimori", "52299", "Поднятие уровня в одиночку"), hit("shikimori", "58567", "Поднятие уровня 2")
	sa1.GroupKey, sa2.GroupKey = &key, &key
	single := hit("shikimori", "777", "Одиночка")
	res := okPage("shikimori", 1, false, sa1, sa2, single)
	res.Franchises = []apiclient.FranchiseGroup{
		{GroupKey: &key, Name: "Поднятие уровня в одиночку", Titles: 2, Source: "shikimori", ExternalId: "52299"},
		{Name: "Одиночка", Titles: 1, Source: "shikimori", ExternalId: "777"},
	}
	b.api.sourceRes["shikimori"] = res
	b.api.franchiseRes = map[string]*apiclient.FranchisePage{
		"shikimori:52299": {
			Source: "shikimori", Status: apiclient.SearchStatusOk, Page: 1, Name: p("Поднятие уровня в одиночку"), Total: 3,
			Items: []apiclient.SourceHit{hit("shikimori", "52299", "Сезон 1"), hit("shikimori", "58567", "Сезон 2"), hit("shikimori", "64546", "Фильм")},
		},
	}
	return b
}

func TestResultsAreATableWithTheQueryInTheHeaderAndButtonsInCellsAndAThreeButtonPager(t *testing.T) {
	res := okPage("shikimori", 1, false, hit("shikimori", "52299", "Поднятие уровня"), hit("shikimori", "58567", "Поднятие уровня 2"))
	v := searchScreenView(screen(res))
	if strings.Contains(v.Rich, "Результаты") || strings.Contains(v.Text, "Результаты") {
		t.Errorf("строки «Результаты поиска» нет: %s", v.Rich)
	}
	if !strings.Contains(v.Rich, `<table bordered><tr><td colspan="3" align="center"><b>solo</b></td></tr><tr><th>Название</th><th>Тип</th><th>Год</th></tr>`) {
		t.Errorf("запрос — первая строка таблицы, под ним шапка «Название / Тип / Год»: %s", v.Rich)
	}
	table := v.Rich[:strings.Index(v.Rich, "</table>")]
	if strings.Count(table, "<tg-button") != 2 || !strings.Contains(table, `<td align="center"><tg-button type="callback_data" data="ts:shikimori:52299:s.1">`) {
		t.Errorf("варианты — кнопки в ячейках таблицы: %s", v.Rich)
	}
	// варианты не дублируются клавиатурой под сообщением: там только «Поиск» и «Меню»
	for _, r := range v.Rows {
		for _, bt := range r {
			if strings.HasPrefix(bt.Data, "ts:") {
				t.Errorf("результат продублирован в клавиатуре: %+v", bt)
			}
		}
	}
	// страницы под таблицей: всегда три кнопки, стрелки по краям, цифра посередине; крайние — «пустые»
	after := v.Rich[strings.Index(v.Rich, "</table>"):]
	wantPager := `<tg-button-row align="center"><tg-button type="callback_data" data="nop">■</tg-button><tg-button type="callback_data" data="sp:ab12c:1">1</tg-button><tg-button type="callback_data" data="nop">■</tg-button></tg-button-row>`
	if !strings.HasPrefix(after, "</table>"+wantPager) {
		t.Errorf("страницы сразу под таблицей, три кнопки, без соседей:\n%s", after)
	}
	// разделитель — после страниц и перед кнопками источников
	if strings.Index(v.Rich, "<hr>") < strings.Index(v.Rich, wantPager) || strings.Index(v.Rich, "<hr>") > strings.Index(v.Rich, "sx:ab12c:shikimori") {
		t.Errorf("разделитель перед кнопками в сообщении: %s", v.Rich)
	}
	// посередине страницы: обе стрелки рабочие
	mid := screen(okPage("shikimori", 3, true, hit("shikimori", "1", "X")))
	mid.Page = 3
	r := searchScreenView(mid).Rich
	if !strings.Contains(r, `data="sp:ab12c:2">◂`) || !strings.Contains(r, `data="sp:ab12c:3">3`) || !strings.Contains(r, `data="sp:ab12c:4">▸`) {
		t.Errorf("стрелки и номер: %s", r)
	}
	// без Rich те же варианты и страницы — обычной клавиатурой, источники сверху
	if len(v.Inline) != 1 || len(v.ClassicOnly) != 3 || len(v.ClassicOnly[2]) != 3 {
		t.Errorf("запасная клавиатура: inline %d, classic %d", len(v.Inline), len(v.ClassicOnly))
	}
}

func TestWaitingScreenKeepsTheButtonsInsideTheBubble(t *testing.T) {
	sc := screen(nil)
	sc.Waiting = true
	v := searchScreenView(sc)
	for _, want := range []string{"<th>solo</th>", "Ищу", "<hr>", "sx:ab12c:shikimori", "sx:ab12c:anilist"} {
		if !strings.Contains(v.Rich, want) {
			t.Errorf("на экране ожидания нет %q: %s", want, v.Rich)
		}
	}
	if strings.Contains(v.Rich, "data=\"sp:") || strings.Contains(v.Rich, "data=\"nop\"") {
		t.Errorf("страниц на экране ожидания нет: %s", v.Rich)
	}
	// в живом потоке: на момент запроса к источнику экран уже «Ищу…» с теми же кнопками источников
	b := twoSources()
	var atCall []any
	b.api.onSource = func() { atCall = append(atCall, b.tg.sentOrEdited()) }
	b.say("solo")
	if len(atCall) != 1 || !strings.Contains(sprintMarkup(atCall[0]), "sx:") || !strings.Contains(b.tg.shownText(), "Ищу") {
		t.Errorf("кнопки источников остаются, пока идёт запрос: %v", atCall)
	}
}

func TestPagerIsThreeButtonsEvenOnASinglePageAndInTheLocalSearch(t *testing.T) {
	v := searchScreenView(screen(okPage("shikimori", 1, false, hit("shikimori", "1", "X"))))
	last := v.ClassicOnly[len(v.ClassicOnly)-1]
	if len(last) != 3 || last[0].Data != "nop" || last[2].Data != "nop" || last[1].Text != "1" {
		t.Errorf("одна страница: %+v", last)
	}
	local := catalogView("атака", 2, false, catalogHit(1, "Атака"))
	lp := local.ClassicOnly[len(local.ClassicOnly)-1]
	if len(lp) != 3 || lp[0].Data != "sp:ab12c:1" || lp[1].Text != "2" || lp[2].Data != "nop" {
		t.Errorf("локальный поиск, последняя страница: %+v", lp)
	}
	if !strings.Contains(local.Rich, "<b>атака</b>") || !strings.Contains(local.Rich, "<th>Название</th><th>Тип</th><th>Год</th>") || strings.Contains(local.Rich, "Результаты") {
		t.Errorf("локальный поиск тоже таблицей с запросом в шапке: %s", local.Rich)
	}
}

func TestNopButtonDoesNothing(t *testing.T) {
	b := twoSources()
	b.say("solo")
	calls, edits := len(b.api.calls), len(b.tg.edits)
	b.press("nop", 50, false)
	if len(b.api.calls) != calls || len(b.tg.edits) != edits {
		t.Errorf("крайняя стрелка ничего не меняет: API %d→%d, правок %d→%d", calls, len(b.api.calls), edits, len(b.tg.edits))
	}
}

// lastKB — клавиатура последнего показанного экрана строкой «текст|данные|стиль» на кнопку.
func lastKB(b *testBot) string {
	var out []string
	for _, r := range lastKeyboard(b) {
		for _, bt := range r {
			out = append(out, bt.Text+"|"+bt.CallbackData+"|"+bt.Style)
		}
	}
	return strings.Join(out, "\n")
}

// ---------- франшизы ----------

func TestModeButtonsAppearOnlyForSourcesWithFranchisesAndSwitchTheTable(t *testing.T) {
	b := franchiseBot()
	b.say("solo")
	st := searchState(b)
	kb := lastKB(b)
	if !strings.Contains(kb, "По франшизам|sg:"+st.ID+":f|") || !strings.Contains(kb, "По тайтлам|sg:"+st.ID+":t|primary") {
		t.Fatalf("выбор «по франшизам / по тайтлам», по умолчанию — по тайтлам: %s", kb)
	}
	// режим «по франшизам»: строки — франшизы; единственный тайтл без франшизы открывается как обычный результат
	b.press("sg:"+st.ID+":f", 50, false)
	if searchState(b).Mode != "f" {
		t.Fatalf("режим сохранён в состоянии: %+v", searchState(b))
	}
	kb = lastKB(b)
	if !strings.Contains(kb, "Поднятие уровня в одиночку · франшиза|fk:shikimori:52299:1|") || !strings.Contains(kb, "Одиночка|ts:shikimori:777:s.1|") {
		t.Errorf("таблица по франшизам: %s", kb)
	}
	if strings.Contains(kb, "Поднятие уровня 2") {
		t.Errorf("второй сезон не отдельной строкой — он внутри франшизы: %s", kb)
	}
	if !strings.Contains(kb, "По франшизам|sg:"+st.ID+":f|primary") {
		t.Errorf("активный режим подсвечен: %s", kb)
	}
	// запрос в API при переключении режима тот же (ответ уже содержит группы): страница и источник сохранились
	if last := b.api.sourceCalls[len(b.api.sourceCalls)-1]; last != (sourceCall{"shikimori", "solo", 1}) {
		t.Errorf("запрос: %+v", last)
	}
	// режим переживает новый запрос; повторное нажатие на выбранный режим ничего не перерисовывает
	b.say("naruto")
	if searchState(b).Mode != "f" {
		t.Errorf("режим сохраняется между запросами: %+v", searchState(b))
	}
	n := len(b.api.sourceCalls)
	b.press("sg:"+searchState(b).ID+":f", 50, false)
	if len(b.api.sourceCalls) != n {
		t.Error("режим уже выбран: запроса нет")
	}
	// источник без франшиз: ряда нет и режим «по франшизам» не действует
	b.press("sx:"+searchState(b).ID+":anilist", 50, false)
	kb = lastKB(b)
	if strings.Contains(kb, "sg:") || !strings.Contains(kb, "Ore dake Level Up na Ken|ts:anilist:151807:s.1|") {
		t.Errorf("у AniList франшиз нет: обычные тайтлы без выбора режима: %s", kb)
	}
	b.press("sg:"+searchState(b).ID+":f", 50, false)
	if kb := lastKB(b); strings.Contains(kb, "sg:") || !strings.Contains(kb, "ts:anilist:151807") {
		t.Errorf("режим «по франшизам» у источника без франшиз не действует: %s", kb)
	}
	// устаревший экран и испорченный режим
	b.press("sg:zzzzz:t", 50, false)
	if !strings.Contains(b.tg.shownText(), "Поиск устарел") {
		t.Errorf("устаревшая кнопка режима: %q", b.tg.shownText())
	}
}

func TestFranchiseViewListsMembersWithBackToTheSearchPage(t *testing.T) {
	b := franchiseBot()
	b.say("solo")
	st := searchState(b)
	b.press("sp:"+st.ID+":2", 50, false) // уйти на страницу 2: «Назад» вернёт именно на неё
	b.press("fr:shikimori:52299:1:2", 50, false)
	if got := b.api.franchiseCalls; len(got) != 1 || got[0] != (sourceCall{"shikimori", "52299", 1}) {
		t.Fatalf("запрос состава: %+v", got)
	}
	kb := lastKB(b)
	for _, want := range []string{"Сезон 1|ts:shikimori:52299:f.shikimori.52299.1.2|", "Сезон 2|ts:shikimori:58567:f.shikimori.52299.1.2|", "Фильм|ts:shikimori:64546:", "■|nop|", "1|nop|", "■|nop|", "Назад|"} {
		if !strings.Contains(kb, want) {
			t.Errorf("нет %q в %s", want, kb)
		}
	}
	if text := b.tg.shownText(); !strings.Contains(text, "Поднятие уровня в одиночку") {
		t.Errorf("название франшизы в шапке: %q", text)
	}
	// «Назад» из карточки участника ведёт в состав франшизы на ту же страницу
	if got := backCallback("f.shikimori.52299.1.2"); got != "fr:shikimori:52299:1:2" {
		t.Errorf("токен возврата в состав: %q", got)
	}
}

func TestFranchiseViewStatesAndBrokenButtons(t *testing.T) {
	b := franchiseBot()
	b.api.franchiseErr = errNet
	b.press("fr:shikimori:52299:1:1", 50, false)
	if text, kb := b.tg.shownText(), lastKB(b); !strings.Contains(text, "сейчас недоступен") || !strings.Contains(kb, "🔄 Повторить|fr:shikimori:52299:1:1|") {
		t.Errorf("нет ответа от API: источник недоступен с повтором: %q %s", text, kb)
	}
	b2 := franchiseBot()
	b2.api.srcCard = sourceCard(true, nil)
	b2.press("fr:shikimori:777:1:3", 50, false) // франшизы нет: вместо пустого состава открывается сам тайтл, «Назад» ведёт к поиску
	if got := b2.api.srcCardReqs; len(got) != 1 || got[0] != [2]string{"shikimori", "777"} {
		t.Errorf("пустой состав: открыта карточка самого тайтла: %+v", got)
	}
	if kb := lastKB(b2); !strings.Contains(kb, "Назад|") {
		t.Errorf("у карточки есть ряд навигации: %s", kb)
	}
	b3 := franchiseBot()
	b3.api.franchiseErr = problem("not_found", 404, nil)
	b3.press("fr:shikimori:52299:1:1", 50, false)
	if kb := lastKB(b3); !strings.Contains(kb, "Назад|") {
		t.Errorf("ошибка API: у экрана есть ряд навигации: %s", kb)
	}
	for _, bad := range []string{"fr:Shiki:1:1:1", "fr:shikimori:abc:1:1", "fr:shikimori:1:0:1", "fr:shikimori:1:1:x", "fr:shikimori:1:1"} {
		bb := franchiseBot()
		bb.press(bad, 50, false)
		if len(bb.api.franchiseCalls) != 0 {
			t.Errorf("испорченная кнопка %q не доходит до API", bad)
		}
	}
	// токен возврата с мусором ведёт в меню, а не в чужой экран
	for _, bad := range []string{"f.Shiki.1.1.1", "f.shikimori.x.1.1", "f.shikimori.1.0.1", "f.shikimori.1.1", "f.shikimori.1.1.1.1"} {
		if got := backCallback(bad); got != actMenu {
			t.Errorf("токен %q: %q", bad, got)
		}
	}
}

func TestAnEarlierSlowAnswerDoesNotOverwriteTheNewerScreen(t *testing.T) {
	b := twoSources()
	b.say("solo")
	st := searchState(b)
	// пока идёт запрос к Shikimori, пользователь переключает источник (кнопки на экране ожидания остаются)
	b.api.onSource = func() {
		b.api.onSource = nil
		next := searchState(b)
		next.Source = "anilist"
		_ = b.store.SetSearch(context.Background(), testUser, next)
	}
	edits := len(b.tg.edits)
	b.press("sp:"+st.ID+":1", 50, false)
	if len(b.tg.edits) != edits {
		t.Errorf("устаревший ответ не рисуется поверх нового экрана: %v", b.tg.edits[edits:])
	}
}

func TestCallbackDataOfNewButtonsFitsTheLimitForTheLongestSources(t *testing.T) {
	key := "anilibria:x"
	g := apiclient.FranchiseGroup{GroupKey: &key, Name: "Длинное название франшизы", Titles: 1, Source: "anilibria", ExternalId: "999999999999"}
	for _, bt := range []Button{groupButton("ru", g, 10), hitButton("ru", hit("anilibria", "999999999999", "X"), backFranchise("anilibria", "999999999999", 10, 10))} {
		if len(bt.Data) > maxCallbackData || bt.Data == actMenu {
			t.Errorf("callback_data %d байт: %q", len(bt.Data), bt.Data)
		}
	}
	for _, data := range []string{"sg:ab12c:f", "fr:anilibria:999999999999:10:10", "nop"} {
		if _, ok := parseCallback(data); !ok {
			t.Errorf("не разобрана: %q", data)
		}
	}
}

func TestLookupGroupsOpenTheFranchiseOnDemandAndASingleMemberOpensTheCard(t *testing.T) {
	// AniLiberty не кладёт ключ франшизы в результаты поиска: группа помечена Lookup, кнопка ведёт в состав, подпись «франшиза» не ставится
	g := apiclient.FranchiseGroup{Name: "Истории монстров", Titles: 1, Source: "anilibria", ExternalId: "9000", Lookup: true}
	if bt := groupButton("ru", g, 2); bt.Data != "fk:anilibria:9000:2" || bt.Text != "Истории монстров" {
		t.Errorf("кнопка группы с запросом по требованию: %+v", bt)
	}
	// без ключа и без Lookup (Shikimori: франшизы у тайтла нет) — обычный результат
	g.Lookup = false
	if bt := groupButton("ru", g, 2); !strings.HasPrefix(bt.Data, "ts:anilibria:9000:") {
		t.Errorf("тайтл без франшизы: %+v", bt)
	}
	// во франшизе один тайтл: сразу карточка, без «состава» из одной строки
	b := franchiseBot()
	b.api.srcCard = sourceCard(true, nil)
	b.api.franchiseRes["shikimori:5"] = &apiclient.FranchisePage{
		Source: "shikimori", Status: apiclient.SearchStatusOk, Page: 1, Total: 1, Items: []apiclient.SourceHit{hit("shikimori", "5", "Один")},
	}
	b.press("fr:shikimori:5:1:1", 50, false)
	if got := b.api.srcCardReqs; len(got) != 1 || got[0] != [2]string{"shikimori", "5"} {
		t.Errorf("единственный участник открывается карточкой: %+v", got)
	}
	// тайтл уже в каталоге — обычная карточка
	known := hit("shikimori", "6", "Известный")
	known.TitleId = p(int64(7))
	b2 := franchiseBot()
	b2.api.card = cardFix(7, nil)
	b2.api.franchiseRes["shikimori:6"] = &apiclient.FranchisePage{Source: "shikimori", Status: apiclient.SearchStatusOk, Page: 1, Total: 1, Items: []apiclient.SourceHit{known}}
	b2.press("fr:shikimori:6:1:1", 50, false)
	if len(b2.api.srcCardReqs) != 0 || b2.api.called("Title") == 0 {
		t.Errorf("тайтл из каталога открывается обычной карточкой: %v", b2.api.calls)
	}
}

// ---------- подписи кнопок: длинные названия ----------

func TestLongTitlesAreCutFromTheMiddleSoSeasonsStayApartAndSuffixStays(t *testing.T) {
	season1 := "Непринуждённая жизнь в другом мире экс-рабов, вторая часть, сезон 1"
	season2 := "Непринуждённая жизнь в другом мире экс-рабов, вторая часть, сезон 2"
	a, b := hit("shikimori", "1", season1), hit("shikimori", "2", season2)
	a.Kind, a.Year = p("tv"), p(int32(2024))
	la, lb := hitLine("ru", a), hitLine("ru", b)
	if la == lb {
		t.Fatalf("сезоны различимы после сокращения: %q", la)
	}
	for _, l := range []string{la, lb} {
		if n := len([]rune(l)); n > lineMax {
			t.Errorf("подпись %d рун > %d: %q", n, lineMax, l)
		}
	}
	if !strings.HasSuffix(la, "· ТВ-сериал · 2024") {
		t.Errorf("вид и год остаются в конце: %q", la)
	}
	if !strings.HasSuffix(lb, "сезон 2") {
		t.Errorf("конец названия на месте: %q", lb)
	}
	// короткие названия не трогаются
	if got := hitLine("ru", hit("shikimori", "3", "Cowboy Bebop")); got != "Cowboy Bebop" {
		t.Errorf("короткое название: %q", got)
	}
	// совсем одинаковые подписи в одной таблице различаются номером
	same := okPage("shikimori", 1, false, hit("shikimori", "5", "Одно и то же"), hit("shikimori", "6", "Одно и то же"), hit("shikimori", "7", "Одно и то же"))
	v := searchScreenView(screen(same))
	var labels []string
	for _, r := range v.ClassicOnly[:3] {
		labels = append(labels, r[0].Text)
	}
	if strings.Join(labels, "|") != "Одно и то же|Одно и то же (2)|Одно и то же (3)" {
		t.Errorf("повторы различаются номером: %q", labels)
	}
	// в Rich-таблице кнопка франшизы укладывается в ширину одной колонки вместе с подписью «· франшиза»
	long := strings.Repeat("Очень длинное название франшизы ", 4)
	g := apiclient.FranchiseGroup{Name: long, Titles: 2, Source: "shikimori", ExternalId: "1", GroupKey: p("shikimori:x")}
	if gb := groupButton("ru", g, 1); !strings.HasSuffix(gb.Text, "· франшиза") || len([]rune(gb.Text)) > nameMaxWide || !strings.Contains(gb.Text, "…") {
		t.Errorf("кнопка франшизы: %q (%d)", gb.Text, len([]rune(gb.Text)))
	}
}

// ---------- таблица: название, тип, год ----------

func TestResultsTableHasNameKindAndYearColumnsAndCutsOnlyTheMiddleOfAVeryLongName(t *testing.T) {
	longName := "Непринуждённая жизнь в другом мире экс-рабов, вторая часть, сезон первый, продолжение"
	a := hit("shikimori", "1", longName)
	a.Kind, a.Year = p("tv"), p(int32(2024))
	b := hit("shikimori", "2", "Поднятие уровня в одиночку")
	b.Kind = p("movie") // года нет
	v := searchScreenView(screen(okPage("shikimori", 1, false, a, b)))
	for _, want := range []string{
		`<tr><th>Название</th><th>Тип</th><th>Год</th></tr>`,
		`</tg-button></td><td align="center">ТВ</td><td align="center">2024</td></tr>`,
		`>Поднятие уровня в одиночку</tg-button></td><td align="center">Фильм</td><td align="center">—</td></tr>`,
	} {
		if !strings.Contains(v.Rich, want) {
			t.Errorf("нет %q в\n%s", want, v.Rich)
		}
	}
	// длинное название сокращено из середины до ширины колонки (Telegram режет кнопку сам, и конец с сезоном пропал бы): начало и конец на месте
	cut := spa.TruncateMiddle(longName, nameMaxColumn)
	if !strings.Contains(v.Rich, ">"+cut+"</tg-button>") || !strings.HasPrefix(cut, "Непринуждённая") || !strings.HasSuffix(cut, "продолжение") || len([]rune(cut)) > nameMaxColumn {
		t.Errorf("сокращение из середины: %q", cut)
	}
	// тип и год не дублируются в кнопке: она несёт только название
	if strings.Contains(v.Rich, "· ТВ") || strings.Contains(v.Rich, "· 2024") {
		t.Errorf("кнопка в таблице без суффикса: %s", v.Rich)
	}
	// без Rich — прежние подписи «название · вид · год» (там колонок нет), длинные сокращены из середины
	cl := v.ClassicOnly[0][0].Text
	if !strings.HasSuffix(cl, "· ТВ-сериал · 2024") || len([]rune(cl)) > lineMax {
		t.Errorf("клавиатура без Rich: %q", cl)
	}
	// одинаковые строки (название, тип, год) различаются номером, а разные тайтлы с общим названием — колонками
	d1, d2 := hit("shikimori", "3", "Одно"), hit("shikimori", "4", "Одно")
	d2.Year = p(int32(2020))
	same := hit("shikimori", "5", "Одно")
	r := searchScreenView(screen(okPage("shikimori", 1, false, d1, d2, same))).Rich
	if !strings.Contains(r, ">Одно</tg-button></td><td align=\"center\">—</td><td align=\"center\">2020</td>") || !strings.Contains(r, ">Одно (2)</tg-button>") {
		t.Errorf("повторы: %s", r)
	}
	// состояния без результатов остаются одноколоночными, без шапки колонок
	empty := searchScreenView(screen(&apiclient.SourceSearchPage{Source: "shikimori", Status: apiclient.SearchStatusEmpty, Page: 1})).Rich
	if strings.Contains(empty, "<th>Тип</th>") {
		t.Errorf("пустая выдача без колонок: %s", empty)
	}
}

func TestFranchiseModeAsksTheApiToMergeRowsAndTitleModeDoesNot(t *testing.T) {
	b := franchiseBot()
	b.say("solo")
	if g := b.api.sourceGroup; len(g) != 1 || g[0] {
		t.Fatalf("по тайтлам склейка не запрашивается: %v", g)
	}
	b.press("sg:"+searchState(b).ID+":f", 50, false)
	if g := b.api.sourceGroup; len(g) != 2 || !g[1] {
		t.Fatalf("по франшизам API просят склеить строки: %v", g)
	}
	b.press("sg:"+searchState(b).ID+":t", 50, false)
	if g := b.api.sourceGroup; len(g) != 3 || g[2] {
		t.Fatalf("и обратно: %v", g)
	}
	// склеенная группа AniLiberty (ключ есть, `lookup` снят) подписана как франшиза и открывает состав
	key := "anilibria:uuid-1"
	g := apiclient.FranchiseGroup{GroupKey: &key, Name: "Поднятие уровня в одиночку", Titles: 2, Source: "anilibria", ExternalId: "9600"}
	if bt := groupButton("ru", g, 1); bt.Data != "fk:anilibria:9600:1" || !strings.HasSuffix(bt.Text, "· франшиза") {
		t.Errorf("склеенная группа: %+v", bt)
	}
}
