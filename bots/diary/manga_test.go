package main

import (
	"strings"
	"testing"
	"time"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

// Раздел «Манга»: те же экраны, что у аниме, со своими записями, счётчиками и словами. Выключена в API — бот о ней не напоминает.

func berserk(progress, volumes int32, rel string, chapters, vols *int32) *apiclient.Entry {
	t := apiclient.TitleBrief{Id: 7, Name: "Берсерк", NameOrig: "Berserk", ReleaseStatus: rel, Kind: p("manga"), Year: p(int32(1989)),
		Manga: &apiclient.MangaBrief{ChaptersTotal: chapters, VolumesTotal: vols}}
	return &apiclient.Entry{Title: t, Status: apiclient.Watching, Progress: progress, ProgressVolumes: &volumes}
}

// newReader — бот, у которого манга включена, а в дневнике один «Берсерк».
func newReader() *testBot {
	b := newTestBot()
	e := berserk(386, 42, "ongoing", nil, nil)
	b.api.sources = &apiclient.SourceList{Manga: true, DefaultSource: p("kitsu"), Sources: []apiclient.SourceInfo{
		{Code: "shikimori", Name: "Shikimori", Manga: true, Capabilities: apiclient.Capabilities{Franchises: true}},
		{Code: "kitsu", Name: "Kitsu"},
	}}
	b.api.mangaSummary = apiclient.Summary{Counts: apiclient.StatusCounts{Watching: 1}, Total: 1, Used: 1, Limit: p(int64(500))}
	b.api.list = &apiclient.EntryPage{Items: []apiclient.Entry{*e}}
	b.api.entry, b.api.patchRes = e, e
	return b
}

func (b *testBot) lastText() string {
	b.tg.mu.Lock()
	defer b.tg.mu.Unlock()
	return b.tg.edits[len(b.tg.edits)-1].Text
}

// buttons — подписи и данные кнопок последнего показанного экрана.
func (b *testBot) buttons() map[string]string {
	b.tg.mu.Lock()
	defer b.tg.mu.Unlock()
	out := map[string]string{}
	if len(b.tg.edits) == 0 {
		return out
	}
	mk, _ := b.tg.edits[len(b.tg.edits)-1].ReplyMarkup.(*models.InlineKeyboardMarkup)
	if mk == nil {
		return out
	}
	for _, r := range mk.InlineKeyboard {
		for _, x := range r {
			out[x.Text] = x.CallbackData
		}
	}
	return out
}

func TestMangaListIsASectionOfTheSameScreen(t *testing.T) {
	b := newReader()
	b.press(actMenu, 5, false)
	if !hasLabel(b.buttons(), "Моя манга (1)") {
		t.Fatalf("в меню нет раздела: %v", b.buttons())
	}
	b.press(actMangaMem, 5, false)
	btns := b.buttons()
	for label, data := range map[string]string{"Аниме": "lm", "Манга": "lmm", "Читаю": "ls:W:r:1", "Прочитано": "ls:C:r:1", "Все": "ls:A:r:1"} {
		if btns[label] != data {
			t.Errorf("%q → %q, ждали %q", label, btns[label], data)
		}
	}
	if !hasLabel(btns, "386/?") {
		t.Errorf("прогресс — главы: %v", btns)
	}
	if b.api.called("DiaryGroups") != 0 || b.api.called("DiarySetListView") != 0 {
		t.Error("у манги нет франшиз, и вид списка аниме она не меняет")
	}

	// вкладку и сортировку манги помнит сам бот, у аниме они свои
	b.press("ls:W:n:1", 5, false)
	b.press(actMenu, 5, false)
	b.press(actMangaMem, 5, false)
	if last := b.api.listCalls[len(b.api.listCalls)-1]; last.Status != "watching" || last.Sort != apiclient.Name {
		t.Errorf("вид списка не запомнен: %+v", last)
	}
	b.press(actListMem, 5, false)
	if last := b.api.listCalls[len(b.api.listCalls)-1]; last.Status != "" || last.Sort != apiclient.Recent {
		t.Errorf("вид списка аниме изменился: %+v", last)
	}
	// фильтр по жанру раздел не путает
	b.press("lg:5:A", 5, false)
	if last := b.api.listCalls[len(b.api.listCalls)-1]; last.Genre != 5 || len(b.api.listViewSets) != 0 {
		t.Errorf("жанр манги: %+v, вид списка аниме менялся %d раз", last, len(b.api.listViewSets))
	}
}

func hasLabel(btns map[string]string, part string) bool {
	for label := range btns {
		if strings.Contains(label, part) {
			return true
		}
	}
	return false
}

func TestMangaCardMarksChaptersAndVolumes(t *testing.T) {
	b := newReader()
	v := cardView("ru", cardFromEntry(berserk(386, 42, "ongoing", p(int32(380)), p(int32(41)))), "l.W.r.1", cardOpts{})
	for _, want := range []string{"Главы", "Тома", "386 / 380", "42 / 41", "Читаю", "Манга"} {
		if !strings.Contains(v.Rich, want) {
			t.Errorf("нет %q в карточке", want)
		}
	}
	// выходящая манга: число глав у источника отстаёт, потолка нет
	for _, want := range []string{"p:7:387:l.W.r.1", "p:7:385:l.W.r.1", "v:7:43:l.W.r.1", "v:7:41:l.W.r.1", "vn:7:l.W.r.1", "pn:7:l.W.r.1"} {
		if !hasData(v, want) {
			t.Errorf("нет кнопки %s", want)
		}
	}
	// чего у манги нет: уведомлений, выбора источника, озвучки
	for _, no := range []string{"nm:7:", "so:7:", "bd:7:"} {
		if strings.Contains(v.Rich, no) || hasPrefixData(v, no) {
			t.Errorf("лишняя кнопка %s", no)
		}
	}
	// законченная и дочитанная: дальше последней главы и тома некуда
	done := cardView("ru", cardFromEntry(berserk(10, 2, "released", p(int32(10)), p(int32(2)))), "m", cardOpts{})
	if hasData(done, "p:7:11:m") || hasData(done, "v:7:3:m") || !strings.Contains(done.Rich, "завершена") {
		t.Error("у законченной манги есть потолок")
	}

	b.press("v:7:43:l.W.r.1", 5, false)
	if got := b.api.patches[0].Body; got != `{"progress_volumes":43}` {
		t.Errorf("том: %s", got)
	}
	// номер тома вводится текстом; неверный ввод спрашивает снова
	b.press("vn:7:l.W.r.1", 5, false)
	b.say("много")
	b.say("44")
	if n := len(b.api.patches); n != 2 || b.api.patches[1].Body != `{"progress_volumes":44}` {
		t.Errorf("ввод тома: %+v", b.api.patches)
	}
	b.press("pn:7:l.W.r.1", 5, false)
	if text := b.tg.shownText(); !strings.Contains(text, "На какой главе вы остановились? Введите число.") {
		t.Error("у выходящей манги нет предела в приглашении")
	}
	b.say("390")
	if got := b.api.patches[2].Body; got != `{"progress":390}` {
		t.Errorf("глава: %s", got)
	}
}

func hasPrefixData(v View, prefix string) bool {
	for _, rows := range [][][]Button{v.Rows, v.Inline, v.ClassicOnly} {
		for _, r := range rows {
			for _, b := range r {
				if strings.HasPrefix(b.Data, prefix) {
					return true
				}
			}
		}
	}
	return false
}

func TestMangaIsSearchedAndAddedFromItsOwnSources(t *testing.T) {
	b := newReader()
	b.api.sourceRes = map[string]*apiclient.SourceSearchPage{"shikimori": {Source: "shikimori", Status: apiclient.SearchStatusOk, Items: []apiclient.SourceHit{
		{Source: "shikimori", ExternalId: "2", DisplayName: "Берсерк", Kind: p("manga"), Manga: &apiclient.MangaBrief{}},
	}}}
	b.say("берсерк")
	sid := b.store.q[testUser].ID
	b.press("sk:"+sid+":A", 5, false)
	btns := b.buttons()
	if btns["Shikimori"] == "" || btns["Kitsu"] != "" || hasLabel(btns, "По франшизам") {
		t.Errorf("источники манги: %v", btns)
	}
	b.press("sx:"+sid+":shikimori", 5, false)
	if !hasDataValue(b.buttons(), "ti:shikimori:2:s.1") {
		t.Fatalf("результат ведёт на карточку манги: %v", b.buttons())
	}
	b.api.srcCard = &apiclient.SourceCard{Source: "shikimori", ExternalId: "2", DisplayName: "Берсерк", CanAdd: true, Manga: &apiclient.MangaBrief{}}
	b.press("ti:shikimori:2:s.1", 5, false)
	if !hasDataValue(b.buttons(), "ai:shikimori:2:w:s.1") {
		t.Fatalf("кнопки добавления: %v", b.buttons())
	}
	b.api.srcAddRes = &apiclient.CreateResult{Created: true, Entry: *b.api.entry}
	b.press("ai:shikimori:2:w:s.1", 5, false)
	if req := b.api.srcAddReqs[0]; req.Media == nil || *req.Media != manga {
		t.Errorf("добавлено не в мангу: %+v", req)
	}
	// следующий поиск остаётся в разделе
	b.say("бродяга")
	if b.store.q[testUser].Section() != manga {
		t.Error("раздел поиска потерян")
	}
}

func hasDataValue(btns map[string]string, data string) bool {
	for _, d := range btns {
		if d == data {
			return true
		}
	}
	return false
}

func TestMangaStatisticsImportAndFriend(t *testing.T) {
	b := newReader()
	st := statsFix()
	st.Episodes, st.Volumes = 716, p(int64(68))
	b.api.stats = st
	b.press("sv:A:o", 5, false)
	if text := b.lastText(); !strings.Contains(text, "Прочитано глав: 716") || !strings.Contains(text, "Прочитано томов: 68") || strings.Contains(text, "Время просмотра") {
		t.Errorf("статистика манги: %s", text)
	}
	btns := b.buttons()
	if btns["За год"] != "sv:Y:o" || btns["Аниме"] != "sv:a:o" {
		t.Errorf("периоды и раздел: %v", btns)
	}
	b.press("sd:S:w", 5, false) // «Читаю» из статистики открывает список манги
	if last := b.api.mangaCalls[len(b.api.mangaCalls)-1]; last != "DiaryList" {
		t.Errorf("переход из статистики: %v", b.api.mangaCalls)
	}

	b.press(actImport, 5, false)
	if !hasLabel(b.buttons(), "Манга с Shikimori") {
		t.Fatalf("импорта манги нет: %v", b.buttons())
	}
	b.api.importStartRes = &apiclient.ImportJob{Status: "done", Source: "shikimori", Username: "reader", Media: manga, Added: 3, Total: 3, Processed: 3}
	b.press(actImportManga, 5, false)
	b.say("reader")
	if len(b.api.importSources) != 1 || b.api.importSources[0] != "shikimori" || b.api.mangaCalls[len(b.api.mangaCalls)-1] != "ImportStart" {
		t.Errorf("импорт: %v %v", b.api.importSources, b.api.mangaCalls)
	}
	if text := b.lastText(); !strings.Contains(text, "Манга перенесена") {
		t.Errorf("отчёт: %s", text)
	}

	fr := b.api.friends()
	fr.list.Items = []apiclient.FriendItem{{LinkId: 11, Name: "Боря", TheyShow: apiclient.LevelList}}
	fr.diary = &apiclient.FriendDiary{Access: apiclient.LevelList, Counts: apiclient.StatusCounts{Watching: 1}, Items: []apiclient.FriendEntry{
		{Title: b.api.entry.Title, Status: apiclient.Watching, Progress: 386, ProgressVolumes: p(int32(42))},
	}}
	b.press("ud:11:W:1", 5, false)
	if last := b.api.mangaCalls[len(b.api.mangaCalls)-1]; last != "FriendDiary" {
		t.Errorf("дневник друга: %v", b.api.mangaCalls)
	}
	if btns := b.buttons(); btns["Аниме"] != "ud:11:a:1" || btns["Прочитано"] != "ud:11:C:1" || !hasLabel(btns, "386/?") {
		t.Errorf("экран друга: %v", btns)
	}
}

func TestWithoutMangaTheBotLooksAsBefore(t *testing.T) {
	b := newReader()
	b.api.sources.Manga = false
	b.press(actMenu, 5, false)
	b.press("ls:a:r:1", 5, false)
	b.press(actImport, 5, false)
	b.say("наруто")
	if text := b.tg.shownText(); strings.Contains(text, "Моя манга") {
		t.Error("манга выключена, а бот о ней говорит")
	}
	if hasLabel(b.buttons(), "Манга") || len(b.api.mangaCalls) != 0 {
		t.Errorf("лишнее: %v %v", b.buttons(), b.api.mangaCalls)
	}
	// старые кнопки фильтров без раздела остаются рабочими
	for _, data := range []string{"lg:3", "lq:9"} {
		cb, ok := parseCallback(data)
		if !ok || cb.Arg(1) != "a" {
			t.Errorf("%s: %+v %v", data, cb, ok)
		}
	}
}

// Экраны манги не показывают «сырых» ключей и помещаются в пределы Telegram.
func TestEveryMangaScreenHasItsTexts(t *testing.T) {
	kinds := []string{"manga", "manhwa", "manhua", "light_novel", "novel", "one_shot", "doujin"}
	for i, rel := range []string{"anons", "ongoing", "released", "paused", "discontinued"} {
		e := berserk(5, 1, rel, p(int32(10)), p(int32(2)))
		e.Title.Kind = &kinds[i]
		e.Note, e.Rating = p("n"), p(int32(9))
		c := cardFromEntry(e)
		c.Link, c.LinkKnown = &apiclient.WatchLink{Host: "example.com", Url: "https://example.com/b", Status: "pending"}, true
		for name, v := range map[string]View{
			"card":    cardView("ru", c, "l.W.n.99999", cardOpts{}),
			"done":    cardView("ru", c, "m", cardOpts{JustCompleted: true}),
			"status":  statusView("ru", c, "m"),
			"reset":   confirmView("ru", "diary.confirm_reset", c, "diary.btn_yes_from_start", actResetYes, "m"),
			"chapter": episodePromptView("ru", c, "m", ""),
			"volume":  volumePromptView("ru", c, "m", ""),
			"link":    linkMenuView("ru", c, "m"),
			"linkask": linkPromptView("ru", c, "m", ""),
			"source": sourceCardView("ru", &apiclient.SourceCard{Source: "shikimori", ExternalId: "123456789012", DisplayName: "Берсерк", CanAdd: true,
				Kind: &kinds[(i+2)%len(kinds)], ReleaseStatus: &rel, Manga: &apiclient.MangaBrief{}}, "s.99999"),
			"stats":       statsView("ru", &apiclient.Stats{Period: apiclient.Year}, "o", listExtra{Media: manga, Sections: true}),
			"import":      importAskView("ru", importMangaSource),
			"source list": importSourceView("ru", true),
		} {
			checkScreen(t, rel+"/"+name, v, maxText)
		}
	}
}

// Уведомления о главах: меню без времени и озвучки, честное «глав не видели», сообщение о вышедшей главе.
func TestMangaNotificationsAreAboutChapters(t *testing.T) {
	b := newReader()
	b.api.card = &apiclient.TitleCard{Title: apiclient.TitleDetails{Id: 7, Name: "Берсерк", ReleaseStatus: "ongoing", Manga: &apiclient.MangaBrief{},
		LatestChapter: &apiclient.LatestChapter{Number: 386, At: time.Date(2026, 7, 9, 0, 0, 0, 0, time.UTC)}}}
	b.press("t:7:m", 5, false)
	if hasDataPrefix(b.buttons(), actNotifyMenu+":7:") {
		t.Error("источник глав выключен, а уведомления предложены")
	}
	b.api.sources.Chapters = true
	b.press("t:7:m", 5, false)
	if !hasDataPrefix(b.buttons(), actNotifyMenu+":7:") {
		t.Fatalf("нет кнопки уведомлений: %v", b.buttons())
	}

	of := notifySubject{Name: "Берсерк", Media: manga, Latest: b.api.card.Title.LatestChapter}
	v := notifyMenuView("ru", of, &apiclient.TitleNotify{Available: true, DubAvailable: true}, "7", "m")
	checkScreen(t, "меню глав", v, maxText)
	for _, want := range []string{"Выход глав", "386 · 09.07.2026", "MangaUpdates"} {
		if !strings.Contains(v.Rich, want) || !strings.Contains(v.Text, want) {
			t.Errorf("нет %q: %s", want, v.Text)
		}
	}
	if !hasData(v, actNotifySet+":7:1:m") || hasPrefixData(v, actNotifyLead) || hasPrefixData(v, actNotifyDub) || strings.Contains(v.Rich, "Озвучка") {
		t.Errorf("кнопки меню: %+v", v.Rows)
	}
	none := notifyMenuView("ru", of, &apiclient.TitleNotify{UnavailableReason: p("no_chapters")}, "7", "m")
	if len(none.Rows) != 0 || !strings.Contains(none.Text, "официальных глав на английском пока не видели") {
		t.Errorf("обещаем пустое: %s", none.Text)
	}

	for id := range int64(notifyVariants) {
		d := notifyData{DeliveryID: id, TitleID: 7, Name: "Берсерк", Episode: 387, Episodes: []float64{386, 387}, Phase: "released", Media: manga}
		n := releaseNotifyView(d, time.Now())
		checkScreen(t, "глава", n, maxText)
		if !strings.Contains(n.Text, "главы 386 и 387") || !strings.Contains(n.Text, "на английском") || strings.Contains(n.Text, "сери") {
			t.Errorf("сообщение: %s", n.Text)
		}
	}
	if r := reminderView(notifyData{Name: "Берсерк", Episode: 387, Media: manga}); !strings.Contains(r.Text, "глава 387") {
		t.Errorf("напоминание: %s", r.Text)
	}
}

func hasDataPrefix(btns map[string]string, prefix string) bool {
	for _, d := range btns {
		if strings.HasPrefix(d, prefix) {
			return true
		}
	}
	return false
}
