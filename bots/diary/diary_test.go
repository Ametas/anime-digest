package main

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
)

// ---------- меню, поиск, список ----------

func TestStartShowsTheMenuWithCounts(t *testing.T) {
	b := newTestBot()
	b.say("/start")
	if len(b.tg.sent) != 1 || !strings.Contains(b.tg.sent[0].Text, "Всего: 6") {
		t.Fatalf("меню: %+v", b.tg.sent)
	}
}

func TestSearchFlowEditsTheSameMessageAndTidiesTheUsersText(t *testing.T) {
	b := newTestBot()
	b.api.search = &apiclient.SearchPage{Items: []apiclient.SearchItem{{Id: 7, Name: "Атака титанов", ReleaseStatus: "released"}}}

	b.press("sq", 50, false) // «Поиск» в меню: то же сообщение превращается в приглашение
	if len(b.tg.edits) != 1 || b.tg.edits[0].MessageID != 50 || !strings.Contains(b.tg.edits[0].Text, "Введите название") {
		t.Fatalf("приглашение: %+v", b.tg.edits)
	}
	fsm, _ := b.store.FSM(context.Background(), testUser)
	if fsm.Kind != fsmSearch || fsm.MsgID != 50 {
		t.Fatalf("FSM: %+v", fsm)
	}

	b.say("атака титонов") // сообщение пользователя с id 7
	if len(b.tg.sent) != 0 {
		t.Errorf("результаты правят то же сообщение, а не шлют новое: %+v", b.tg.sent)
	}
	// приглашение → «Ищу…» → результаты: всё правки одного сообщения
	if len(b.tg.edits) != 3 || b.tg.edits[1].MessageID != 50 || !strings.Contains(b.tg.edits[1].Text, "Ищу «атака титонов»") ||
		b.tg.edits[2].MessageID != 50 || !strings.Contains(b.tg.edits[2].Text, "атака титонов") || strings.Contains(b.tg.edits[2].Text, "Результаты") {
		t.Fatalf("экран ожидания и результаты: %+v", b.tg.edits)
	}
	if len(b.tg.deleted) != 1 || b.tg.deleted[0] != 7 {
		t.Errorf("текст пользователя убирается: %v", b.tg.deleted)
	}
	if got, _ := b.store.FSM(context.Background(), testUser); got.Kind != "" {
		t.Errorf("после поиска ожидания нет: %+v", got)
	}
	if b.api.searchQs[0] != "атака титонов" {
		t.Errorf("запрос в API: %v", b.api.searchQs)
	}
}

func TestPlainTextWithoutAnyStateIsASearch(t *testing.T) {
	b := newTestBot()
	b.api.search = &apiclient.SearchPage{}
	b.say("наруто")
	if b.api.called("Search") != 1 || !strings.Contains(b.tg.shownText(), "ничего не нашлось") {
		t.Errorf("calls=%v text=%q", b.api.calls, b.tg.shownText())
	}
}

func TestSearchPagesUseTheRememberedQueryAndStaleOnesAskAgain(t *testing.T) {
	b := newTestBot()
	b.api.search = &apiclient.SearchPage{Items: []apiclient.SearchItem{{Id: 1, Name: "A", ReleaseStatus: "released"}}, HasMore: true}
	b.say("блич")
	b.press("sp:2", 50, false)
	if b.api.called("Search") != 2 {
		t.Fatalf("calls=%v", b.api.calls)
	}
	// запрос забыт (Redis очищен): кнопка «вперёд» не падает, а просит ввести заново
	b2 := newTestBot()
	b2.press("sp:2", 50, false)
	if b2.api.called("Search") != 0 || !strings.Contains(b2.tg.shownText(), "Введите название") {
		t.Errorf("устаревший поиск: %q", b2.tg.shownText())
	}
}

func TestSearchTooShortAndApiErrorsAreFriendly(t *testing.T) {
	b := newTestBot()
	b.api.searchErr = problem("invalid_payload", 400, nil)
	b.say("а")
	if !strings.Contains(b.tg.shownText(), "нужно хотя бы 2 символа") {
		t.Errorf("%q", b.tg.shownText())
	}
	b2 := newTestBot()
	b2.api.searchErr = errNet
	b2.say("наруто")
	got := b2.tg.shownText()
	if !strings.Contains(got, "Не получилось") || strings.Contains(got, "10.0.0.1") || strings.Contains(got, "refused") {
		t.Errorf("ошибка без технических деталей: %q", got)
	}
}

func TestListPagingStoresCursorsAndRecoversFromAnExpiredOne(t *testing.T) {
	b := newTestBot()
	items := []apiclient.Entry{*entryFix(1, apiclient.Watching, 1, nil)}
	b.api.list = &apiclient.EntryPage{Items: items, NextCursor: p("cursor-2")}

	b.press("ls:w:r:1", 50, false)
	if len(b.api.listCalls) != 1 || b.api.listCalls[0] != (listCall{Status: "watching", Sort: apiclient.Recent}) {
		t.Fatalf("первая страница: %+v", b.api.listCalls)
	}
	b.press("ls:w:r:2", 50, false) // курсор следующей страницы сохранён
	if got := b.api.listCalls[1]; got.Cursor != "cursor-2" {
		t.Fatalf("вторая страница должна идти с курсором: %+v", got)
	}
	// курсор страницы 5 неизвестен (протух) — показываем первую, а не падаем
	b.press("ls:w:r:5", 50, false)
	if got := b.api.listCalls[2]; got.Cursor != "" {
		t.Errorf("протухший курсор → первая страница: %+v", got)
	}
	// сортировка по названию и «все»
	b.press("ls:a:n:1", 50, false)
	if got := b.api.listCalls[3]; got != (listCall{Status: "", Sort: apiclient.Name}) {
		t.Errorf("%+v", got)
	}
}

// ---------- карточка ----------

func TestCardWithPosterIsSentAsAPhotoAndTheFileIDIsCached(t *testing.T) {
	b := newTestBot()
	b.api.card = cardFix(7, nil)
	b.press("t:7:s.1", 50, false) // из текстового списка в фото: старое сообщение убирается, новое — фото
	if len(b.tg.photos) != 1 {
		t.Fatalf("фото: %+v", b.tg.photos)
	}
	if got := b.tg.photos[0].Photo.(*models.InputFileString).Data; got != "https://img.example/sg.jpg" {
		t.Errorf("в первый раз фото уходит по URL: %q", got)
	}
	if len(b.tg.deleted) != 1 || b.tg.deleted[0] != 50 {
		t.Errorf("текст → фото: старое сообщение удалено: %v", b.tg.deleted)
	}
	if !strings.Contains(b.tg.photos[0].Caption, "Врата Штейна") || len(b.tg.sent) != 0 {
		t.Errorf("подпись: %q", b.tg.photos[0].Caption)
	}
	id, _ := b.store.FileID(context.Background(), 7)
	if id == "" {
		t.Fatal("file_id постера должен кешироваться")
	}
	// повторный показ идёт по file_id, а не по URL
	b.press("t:7:s.1", 51, true)
	if len(b.tg.captions) != 1 {
		t.Errorf("фото → фото: правится подпись: %+v", b.tg.captions)
	}
	b.press("t:7:s.1", 52, false)
	last := b.tg.photos[len(b.tg.photos)-1]
	if got := last.Photo.(*models.InputFileString).Data; got != id {
		t.Errorf("повторно фото уходит по закешированному file_id: %q, ожидали %q", got, id)
	}
}

func TestPosterFailureFallsBackToATextCardAndIsRememberedAsBad(t *testing.T) {
	b := newTestBot()
	b.api.card = cardFix(7, nil)
	b.tg.photoErr = errors.New("Bad Request: wrong file identifier/HTTP URL specified")
	b.press("t:7:m", 50, false)
	if len(b.tg.photos) != 1 || len(b.tg.sent) != 1 {
		t.Fatalf("попытка фото и запасная текстовая карточка: photos=%d sent=%d", len(b.tg.photos), len(b.tg.sent))
	}
	if !strings.Contains(b.tg.sent[0].Text, "Врата Штейна") || b.tg.sent[0].ReplyMarkup == nil {
		t.Errorf("запасная карточка полная и с кнопками: %+v", b.tg.sent[0])
	}
	if bad, _ := b.store.PosterBad(context.Background(), 7); !bad {
		t.Error("плохой постер запоминается")
	}
	// следующий показ уже не пытается загрузить фото
	b.press("t:7:m", 51, false)
	if len(b.tg.photos) != 1 {
		t.Errorf("повторно фото не пробуем: %d", len(b.tg.photos))
	}
}

func TestCardFromMissingTitleExplainsAndOffersWayBack(t *testing.T) {
	b := newTestBot()
	b.api.cardErr = problem("not_found", 404, nil)
	b.press("t:7:s.2", 50, false)
	got := b.tg.shownText()
	if !strings.Contains(got, "нет в каталоге") {
		t.Errorf("%q", got)
	}
	if len(b.tg.edits) != 1 || !markupHas(b.tg.edits[0].ReplyMarkup, actBack+"|") && !markupHas(b.tg.edits[0].ReplyMarkup, actMenu) {
		t.Errorf("есть ряд навигации: %+v", b.tg.edits)
	}
}

// sprintMarkup превращает клавиатуру в строку для поиска callback_data и ссылок.
func sprintMarkup(m any) string { return fmt.Sprintf("%+v", m) }

func markupHas(m any, data string) bool { return strings.Contains(sprintMarkup(m), data) }

// ---------- изменение записи ----------

func TestPlusOneSendsTheTargetProgressAndRepeatsAreIdempotent(t *testing.T) {
	b := newTestBot()
	b.api.patchRes = entryFix(7, apiclient.Watching, 15, p(int32(24)))
	b.press("p:7:15:l.w.r.1", 50, true)
	b.press("p:7:15:l.w.r.1", 50, true) // двойной тап или повторная доставка
	if len(b.api.patches) != 2 || b.api.patches[0] != b.api.patches[1] {
		t.Fatalf("оба раза уходит одно и то же целевое значение: %+v", b.api.patches)
	}
	if b.api.patches[0] != (patchCall{7, `{"progress":15}`}) {
		t.Errorf("в тело попадает только прогресс (без null-ов): %+v", b.api.patches[0])
	}
	if len(b.tg.captions) != 2 || !strings.Contains(b.tg.captions[1].Caption, "15 / 24") {
		t.Errorf("карточка обновляется на месте: %+v", b.tg.captions)
	}
	if len(b.tg.sent) != 0 || len(b.tg.photos) != 0 {
		t.Error("лишних сообщений нет")
	}
}

func TestPlusOneBeyondTheAiredEpisodesOnlyShowsAToast(t *testing.T) {
	b := newTestBot()
	b.api.patchErr = problem("invalid_payload", 400, nil)
	b.press("p:7:7:m", 50, true)
	if b.tg.count() != 0 {
		t.Errorf("экран не меняется: %q", b.tg.shownText())
	}
	if len(b.tg.answers) != 1 || !strings.Contains(b.tg.answers[0], "ещё не вышла") {
		t.Errorf("тост: %v", b.tg.answers)
	}
}

func TestLastEpisodeCongratulatesAndOffersRatingInTheSameMessage(t *testing.T) {
	b := newTestBot()
	e := entryFix(7, apiclient.Completed, 24, p(int32(24)))
	e.CompletedNow = true
	b.api.patchRes = e
	b.press("p:7:24:m", 50, true)
	if len(b.tg.captions) != 1 {
		t.Fatalf("то же сообщение: %+v", b.tg.captions)
	}
	c := b.tg.captions[0]
	if !strings.Contains(c.Caption, "Досмотрели") || !strings.Contains(sprintMarkup(c.ReplyMarkup), "rs:7:10:m") {
		t.Errorf("поздравление и оценка: %q %v", c.Caption, c.ReplyMarkup)
	}
}

func TestRatingSetAndClearSendExplicitValues(t *testing.T) {
	b := newTestBot()
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e.Rating = p(int32(8))
	b.api.patchRes = e
	b.press("rs:7:8:m", 50, true)
	b.press("rs:7:0:m", 50, true)
	if b.api.patches[0].Body != `{"rating":8}` || b.api.patches[1].Body != `{"rating":null}` {
		t.Errorf("оценка и её снятие: %+v", b.api.patches)
	}
	b.press("rs:7:11:m", 50, true) // вне диапазона: кнопка испорчена
	if len(b.api.patches) != 2 {
		t.Error("мусорная оценка не доходит до API")
	}
}

func TestMovingBackToPlannedAsksForConfirmationOnlyWhenThereIsSomethingToLose(t *testing.T) {
	b := newTestBot()
	b.api.entry = entryFix(7, apiclient.Watching, 5, p(int32(12)))
	b.api.patchRes = entryFix(7, apiclient.Planned, 0, p(int32(12)))
	b.press("ss:7:p:m", 50, true)
	if len(b.api.patches) != 0 || !strings.Contains(b.tg.shownText(), "Прогресс и оценка обнулятся") {
		t.Fatalf("сначала подтверждение: patches=%v text=%q", b.api.patches, b.tg.shownText())
	}
	b.press("sy:7:m", 50, true)
	if len(b.api.patches) != 1 || b.api.patches[0].Body != `{"status":"planned"}` {
		t.Errorf("после подтверждения: %+v", b.api.patches)
	}
	// нечего терять: без вопросов
	b2 := newTestBot()
	b2.api.entry = entryFix(7, apiclient.Watching, 0, p(int32(12)))
	b2.api.patchRes = entryFix(7, apiclient.Planned, 0, p(int32(12)))
	b2.press("ss:7:p:m", 50, true)
	if len(b2.api.patches) != 1 {
		t.Errorf("без прогресса и оценки подтверждение не нужно: %+v", b2.api.patches)
	}
	// остальные статусы меняются сразу
	b2.press("ss:7:h:m", 50, true)
	if b2.api.patches[1].Body != `{"status":"on_hold"}` {
		t.Errorf("%+v", b2.api.patches)
	}
}

func TestAddFromTheCardSendsTheChosenStatus(t *testing.T) {
	b := newTestBot()
	b.api.addRes = &apiclient.CreateResult{Created: true, Entry: *entryFix(7, apiclient.Watching, 0, p(int32(12)))}
	b.press("a:7:w:s.1", 50, true)
	if len(b.api.addReqs) != 1 || b.api.addReqs[0].TitleId != 7 || b.api.addReqs[0].Status == nil || *b.api.addReqs[0].Status != apiclient.Watching {
		t.Fatalf("%+v", b.api.addReqs)
	}
	if len(b.tg.captions) != 1 || !strings.Contains(b.tg.captions[0].Caption, "Статус: Смотрю") {
		t.Errorf("карточка стала карточкой записи: %+v", b.tg.captions)
	}
	if len(b.tg.answers) != 1 || b.tg.answers[0] != "Добавлено" {
		t.Errorf("%v", b.tg.answers)
	}
}

// ---------- лимит и ошибки ----------

func TestLimitExceededShowsTheProScreenFromTheHubHelper(t *testing.T) {
	b := newTestBot()
	b.api.addErr = problem("limit_exceeded", 429, map[string]any{"feature": "diary.max_entries", "limit": float64(300), "used": float64(300)})
	b.press("a:7:p:m", 50, true)
	got := b.tg.shownText()
	if !strings.Contains(got, "300") {
		t.Errorf("в тексте лимит из данных тарифа, а не из кода бота: %q", got)
	}
	var link string
	for _, e := range b.tg.sent {
		link += sprintMarkup(e.ReplyMarkup)
	}
	for _, e := range b.tg.edits {
		link += sprintMarkup(e.ReplyMarkup)
	}
	if !strings.Contains(link, "https://t.me/anime_hub_bot?start=") || !strings.Contains(link, "plan_pro") {
		t.Errorf("кнопка «Купить Pro» ведёт в бот-хаб с тарифом: %q", link)
	}
	if !strings.Contains(link, "m") {
		t.Error("есть возврат в меню")
	}
	if len(b.api.addReqs) != 1 {
		t.Error("запрос ушёл ровно один раз")
	}
}

func TestStaleEntryAndUnknownButtonsDoNotCrash(t *testing.T) {
	b := newTestBot()
	b.api.patchErr = problem("not_found", 404, nil)
	b.press("p:7:3:m", 50, true) // запись удалена в другом окне
	if !strings.Contains(b.tg.shownText(), "уже нет в дневнике") {
		t.Errorf("%q", b.tg.shownText())
	}
	b2 := newTestBot()
	b2.press("zzz:1:2", 50, false) // кнопка из старой версии бота
	if len(b2.tg.answers) != 1 || !strings.Contains(b2.tg.answers[0], "устарела") {
		t.Errorf("тост: %v", b2.tg.answers)
	}
	if b2.api.called("DiarySummary") != 1 {
		t.Error("после протухшей кнопки показывается меню")
	}
	b2.press("t:abc:m", 50, false) // id не число
	if b2.api.called("Title") != 0 {
		t.Error("испорченный id не доходит до API")
	}
}

func TestApiFailureNeverLeaksTechnicalDetails(t *testing.T) {
	b := newTestBot()
	b.api.patchErr = errNet
	b.press("p:7:3:m", 50, true)
	got := b.tg.shownText()
	if !strings.Contains(got, "Не получилось") {
		t.Errorf("%q", got)
	}
	for _, leak := range []string{"10.0.0.1", "refused", "request_id", "api 5", "technical"} {
		if strings.Contains(got, leak) {
			t.Errorf("утечка деталей %q: %q", leak, got)
		}
	}
	b2 := newTestBot()
	b2.api.summaryErr = problem("internal", 500, nil)
	b2.say("/menu")
	if strings.Contains(b2.tg.shownText(), "technical") || strings.Contains(b2.tg.shownText(), "zzz") {
		t.Errorf("%q", b2.tg.shownText())
	}
}

// ---------- заметка и удаление ----------

func TestNoteFlowWaitsForTextThenSavesAndRestoresTheCard(t *testing.T) {
	b := newTestBot()
	b.api.entry = entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e.Note = p("класс")
	b.api.patchRes = e

	b.press("nt:7:l.w.r.1", 50, true) // с фото-карточки: приглашение текстовое, поэтому фото заменяется текстом
	if len(b.tg.sent) != 1 || !strings.Contains(b.tg.sent[0].Text, "заметку") || len(b.tg.deleted) != 1 || b.tg.deleted[0] != 50 {
		t.Fatalf("приглашение: sent=%d deleted=%v", len(b.tg.sent), b.tg.deleted)
	}
	fsm, _ := b.store.FSM(context.Background(), testUser)
	if fsm.Kind != fsmNote || fsm.TitleID != 7 || fsm.Back != "l.w.r.1" || fsm.MsgID == 0 {
		t.Fatalf("FSM: %+v", fsm)
	}
	b.say("класс")
	if len(b.api.patches) != 1 || b.api.patches[0].Body != `{"note":"класс"}` {
		t.Fatalf("заметка уходит как есть: %+v", b.api.patches)
	}
	if b.api.called("Search") != 0 {
		t.Error("текст в режиме заметки не должен уходить в поиск")
	}
	if len(b.tg.photos) != 1 {
		t.Errorf("карточка возвращается: %d фото", len(b.tg.photos))
	}
	if got, _ := b.store.FSM(context.Background(), testUser); got.Kind != "" {
		t.Errorf("ожидание снято: %+v", got)
	}
}

func TestTooLongNoteKeepsWaitingAndAsksToShortenIt(t *testing.T) {
	b := newTestBot()
	b.api.entry = entryFix(7, apiclient.Watching, 3, nil)
	b.press("nt:7:m", 50, false)
	b.api.patchErr = problem("invalid_payload", 400, nil)
	b.say(strings.Repeat("я", 1001))
	if !strings.Contains(b.tg.shownText(), "длиннее 1000") {
		t.Errorf("%q", b.tg.shownText())
	}
	if got, _ := b.store.FSM(context.Background(), testUser); got.Kind != fsmNote {
		t.Errorf("ожидание заметки сохраняется: %+v", got)
	}
}

func TestExpiredNoteStateTurnsTextIntoASearchNotAnAccidentalNote(t *testing.T) {
	b := newTestBot()
	b.api.search = &apiclient.SearchPage{}
	b.say("просто текст") // состояния нет
	if len(b.api.patches) != 0 {
		t.Error("без состояния заметка не пишется")
	}
}

func TestDeleteAsksFirstThenRemovesAndReturnsToTheList(t *testing.T) {
	b := newTestBot()
	b.api.entry = entryFix(7, apiclient.Watching, 3, p(int32(12)))
	b.api.list = &apiclient.EntryPage{}
	b.press("dl:7:l.w.r.1", 50, true)
	if len(b.api.deleted) != 0 || !strings.Contains(b.tg.shownText(), "Удалить «Врата Штейна»") {
		t.Fatalf("сначала вопрос: deleted=%v text=%q", b.api.deleted, b.tg.shownText())
	}
	b.press("dy:7:l.w.r.1", 51, true)
	if len(b.api.deleted) != 1 || b.api.deleted[0] != 7 {
		t.Fatalf("удалено: %v", b.api.deleted)
	}
	if b.api.called("DiaryList") != 1 || len(b.api.listCalls) != 1 || b.api.listCalls[0].Status != "watching" {
		t.Errorf("после удаления возврат в тот же список: %+v", b.api.listCalls)
	}
	if b.tg.answers[len(b.tg.answers)-1] != "Убрано из дневника" {
		t.Errorf("%v", b.tg.answers)
	}
	// повторное «Да» (запись уже убрана) — не ошибка
	b.api.delErr = problem("not_found", 404, nil)
	b.press("dy:7:l.w.r.1", 51, false)
	if b.tg.answers[len(b.tg.answers)-1] != "Убрано из дневника" {
		t.Errorf("повтор: %v", b.tg.answers)
	}
}

func TestCommandsClearAnyPendingState(t *testing.T) {
	b := newTestBot()
	b.api.entry = entryFix(7, apiclient.Watching, 3, nil)
	b.press("nt:7:m", 50, false)
	b.say("/menu")
	if got, _ := b.store.FSM(context.Background(), testUser); got.Kind != "" {
		t.Errorf("команда сбрасывает ожидание: %+v", got)
	}
	b.say("/search")
	if got, _ := b.store.FSM(context.Background(), testUser); got.Kind != fsmSearch {
		t.Errorf("/search без запроса ждёт название: %+v", got)
	}
	b.api.search = &apiclient.SearchPage{}
	b.say("/search наруто")
	if b.api.searchQs[len(b.api.searchQs)-1] != "наруто" {
		t.Errorf("/search с запросом ищет сразу: %v", b.api.searchQs)
	}
	b.say("/help")
	if !strings.Contains(b.tg.shownText(), "Дневник просмотра") {
		t.Error("справка")
	}
	b.say("/nonsense")
	if b.api.called("DiarySummary") < 2 {
		t.Error("неизвестная команда ведёт в меню")
	}
}

// ---------- статистика и настройки ----------

func TestStatsCommandAndPeriodButtonsAskTheApiForTheRightPeriod(t *testing.T) {
	b := newTestBot()
	b.api.stats = statsFix()
	b.say("/stats")
	b.press("st:y", 50, false)
	b.press("st:a", 50, false)
	if len(b.api.statsPeriod) != 3 || b.api.statsPeriod[0] != apiclient.All || b.api.statsPeriod[1] != apiclient.Year || b.api.statsPeriod[2] != apiclient.All {
		t.Fatalf("периоды: %v", b.api.statsPeriod)
	}
	if len(b.tg.sent) != 1 || len(b.tg.edits) != 2 {
		t.Errorf("команда шлёт экран, кнопки правят его: sent=%d edits=%d", len(b.tg.sent), len(b.tg.edits))
	}
	b.press("st:x", 50, false) // испорченный период
	if b.api.called("DiaryStats") != 3 {
		t.Error("мусорный период не доходит до API")
	}
}

func TestStatsFailureIsFriendly(t *testing.T) {
	b := newTestBot()
	b.api.statsErr = errNet
	b.press("st:a", 50, false)
	if got := b.tg.shownText(); !strings.Contains(got, "Не получилось") || strings.Contains(got, "10.0.0.1") {
		t.Errorf("%q", got)
	}
}

func TestSettingsFlagsAreSetToAbsoluteValuesAndTheOtherFlagIsKept(t *testing.T) {
	b := newTestBot()
	b.api.settings = apiclient.DiarySettings{ListPublic: false, NotifyNewEpisodes: true}
	b.press("se", 50, false)
	b.press("sf:p:1", 50, false)
	b.press("sf:p:1", 50, false) // повтор того же нажатия
	b.press("sf:n:0", 50, false)
	want := [][2]bool{{true, true}, {true, true}, {true, false}}
	if len(b.api.setCalls) != 3 {
		t.Fatalf("%v", b.api.setCalls)
	}
	for i, w := range want {
		if b.api.setCalls[i] != w {
			t.Errorf("вызов %d: %v, ожидали %v", i, b.api.setCalls[i], w)
		}
	}
	if !strings.Contains(b.tg.shownText(), "Публичный список: ✅") {
		t.Errorf("%q", b.tg.shownText())
	}
	b.press("sf:z:1", 50, false)
	b.press("sf:p:2", 50, false)
	if len(b.api.setCalls) != 3 {
		t.Error("испорченные кнопки не доходят до API")
	}
	// ссылка на хаб берётся из реестра ботов
	if !strings.Contains(sprintMarkup(b.tg.edits[0].ReplyMarkup), "https://t.me/anime_hub_bot?start=from_diary") {
		t.Errorf("ссылка на общие настройки: %v", b.tg.edits[0].ReplyMarkup)
	}
}

// ---------- импорт: сценарии ----------

func TestImportFlowStartsAJobAndShowsLiveProgressInTheSameMessage(t *testing.T) {
	b := newTestBot()
	b.pollEvery = 5 * time.Millisecond
	b.api.importStartRes = importJob("queued", 0, 0)
	b.api.importGets = []*apiclient.ImportJob{importJob("running", 10, 3), importJob("running", 10, 7), importJob("done", 10, 10)}

	b.press("im", 50, false)
	if !strings.Contains(b.tg.shownText(), "Откуда перенести") {
		t.Fatalf("выбор источника: %q", b.tg.shownText())
	}
	b.press("ims", 50, false)
	fsm, _ := b.store.FSM(context.Background(), testUser)
	if fsm.Kind != fsmNick || fsm.MsgID != 50 {
		t.Fatalf("ждём ник: %+v", fsm)
	}
	b.say("morr") // сообщение пользователя 7
	if len(b.api.importStarts) != 1 || b.api.importStarts[0] != "morr" {
		t.Fatalf("старт: %v", b.api.importStarts)
	}
	if len(b.tg.deleted) != 1 || b.tg.deleted[0] != 7 {
		t.Errorf("ник пользователя убирается: %v", b.tg.deleted)
	}
	if b.tg.sentCount() != 0 {
		t.Error("прогресс показывается в том же сообщении, новых нет")
	}
	// живой прогресс: 3/10 → 7/10 → итог, всё правкой того же сообщения
	eventually(t, "итоговый отчёт", func() bool {
		for _, e := range b.tg.editTexts() {
			if strings.Contains(e, "Импорт завершён") {
				return true
			}
		}
		return false
	})
	joined := strings.Join(b.tg.editTexts(), "\n---\n")
	for _, want := range []string{"3 / 10", "7 / 10", "10 / 10"} {
		if !strings.Contains(joined, want) {
			t.Errorf("нет %q в обновлениях:\n%s", want, joined)
		}
	}
	for _, e := range b.tg.edits[len(b.tg.edits)-1:] {
		if e.MessageID != 50 {
			t.Errorf("правится то же сообщение, а не %d", e.MessageID)
		}
	}
}

func TestImportWithoutTheProFlagShowsTheProScreen(t *testing.T) {
	b := newTestBot()
	b.api.importStartErr = problem("feature_disabled", 403, map[string]any{"feature": "diary.import"})
	b.press("ims", 50, false)
	b.say("morr")
	if got := b.tg.shownText(); !strings.Contains(got, "Pro") || b.api.called("ImportGet") != 0 {
		t.Errorf("Pro-экран хаба: %q", got)
	}
	if !strings.Contains(sprintMarkup(b.tg.edits[len(b.tg.edits)-1].ReplyMarkup), "plan_pro") {
		t.Error("кнопка «Купить Pro»")
	}
}

func TestSecondImportShowsTheRunningOne(t *testing.T) {
	b := newTestBot()
	b.pollEvery = time.Hour // наблюдатель в этом тесте не нужен
	b.api.importStartErr = problem("conflict", 409, nil)
	b.api.importActive = importJob("running", 10, 4)
	b.press("ims", 50, false)
	b.say("morr")
	if got := b.tg.shownText(); !strings.Contains(got, "4 / 10") {
		t.Errorf("показан прогресс идущего импорта: %q", got)
	}
}

func TestBadNicknameKeepsWaiting(t *testing.T) {
	b := newTestBot()
	b.api.importStartErr = problem("invalid_payload", 400, nil)
	b.press("ims", 50, false)
	b.say("a/b")
	if !strings.Contains(b.tg.shownText(), "Не похоже на ник") {
		t.Errorf("%q", b.tg.shownText())
	}
	if got, _ := b.store.FSM(context.Background(), testUser); got.Kind != fsmNick {
		t.Errorf("ожидание ника сохраняется: %+v", got)
	}
}

func TestImportCommandResumesTheActiveJobAndRefreshButtonUpdatesIt(t *testing.T) {
	b := newTestBot()
	b.pollEvery = time.Hour
	b.api.importActive = importJob("running", 10, 2)
	b.say("/import")
	if len(b.tg.sent) != 1 || !strings.Contains(b.tg.sent[0].Text, "2 / 10") {
		t.Fatalf("%+v", b.tg.sent)
	}
	b.api.importGets = []*apiclient.ImportJob{importJob("running", 10, 6)}
	b.press("imr:6e068cea-75fe-45e6-839d-ad5a05c20925", 51, false)
	if got := b.tg.editTexts(); len(got) != 1 || !strings.Contains(got[0], "6 / 10") {
		t.Errorf("обновление: %v", got)
	}
	// без активной задачи — выбор источника; «Другие сайты» — инструкция
	b2 := newTestBot()
	b2.say("/import")
	if !strings.Contains(b2.tg.shownText(), "Откуда перенести") {
		t.Errorf("%q", b2.tg.shownText())
	}
	b2.press("imh", 50, false)
	if !strings.Contains(b2.tg.shownText(), "anixart-to-shikimori") {
		t.Errorf("инструкция: %q", b2.tg.shownText())
	}
}

func TestKitsuImportAsksTheNickAndStartsAKitsuJob(t *testing.T) {
	b := newTestBot()
	job := importJob("queued", 0, 0)
	job.Source = "kitsu"
	b.api.importStartRes = job
	b.press("imk", 50, false)
	if got := b.tg.shownText(); !strings.Contains(got, "ник на Kitsu") {
		t.Fatalf("просьба ввести ник: %q", got)
	}
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != fsmNick || fsm.Arg != "kitsu" {
		t.Fatalf("ждём ник Kitsu: %+v", fsm)
	}
	b.say("josh")
	if len(b.api.importSources) != 1 || b.api.importSources[0] != "kitsu" || b.api.importStarts[0] != "josh" {
		t.Fatalf("задача Kitsu: источники %v, ники %v", b.api.importSources, b.api.importStarts)
	}
	if got := b.tg.shownText(); !strings.Contains(got, "Импорт из Kitsu · morr") {
		t.Errorf("прогресс называет источник: %q", got)
	}
	// кнопка прежних экранов (ims) по-прежнему ведёт на Shikimori
	b.press("ims", 50, false)
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Arg != "shikimori" {
		t.Errorf("ims — Shikimori: %+v", fsm)
	}
}

func TestFSMEncodingKeepsTheArgAndReadsTheOldFourFieldRecord(t *testing.T) {
	f := FSM{Kind: fsmNick, MsgID: 7, TitleID: 3, Back: "m", Arg: "kitsu"}
	if got := decodeFSM(f.encode()); got != f {
		t.Errorf("%+v", got)
	}
	if got := decodeFSM("nick|7|3|m"); got.Kind != fsmNick || got.MsgID != 7 || got.Arg != "" {
		t.Errorf("прежняя запись: %+v", got)
	}
}

func TestProgressWatcherStopsWhenTheMessageIsGoneAndNeverSpams(t *testing.T) {
	b := newTestBot()
	b.pollEvery = 5 * time.Millisecond
	b.api.importStartRes = importJob("queued", 0, 0)
	b.api.importGets = []*apiclient.ImportJob{importJob("running", 10, 3)} // «вечно» идёт
	b.tg.editErr = errors.New("Bad Request: message to edit not found")
	b.press("ims", 50, false)
	b.say("morr")
	// первое показ прогресса идёт через обычный путь (при неудачной правке — новым сообщением); дальше шлёт только он
	sentAfterStart := b.tg.sentCount()
	eventually(t, "наблюдатель остановился", func() bool { return b.api.importGetCount() >= 3 })
	time.Sleep(60 * time.Millisecond)
	n := b.api.importGetCount()
	time.Sleep(60 * time.Millisecond)
	if b.api.importGetCount() != n {
		t.Errorf("после трёх неудачных правок наблюдатель должен остановиться")
	}
	if b.tg.sentCount() != sentAfterStart {
		t.Error("вместо потерянного сообщения наблюдатель новые не шлёт")
	}
}

func TestANewImportWatcherReplacesTheOldOne(t *testing.T) {
	b := newTestBot()
	b.pollEvery = 5 * time.Millisecond
	b.api.importActive = importJob("running", 10, 1)
	b.api.importGets = []*apiclient.ImportJob{importJob("running", 10, 5)}
	b.say("/import")
	b.say("/import")
	b.wmu.Lock()
	n := len(b.watchers)
	b.wmu.Unlock()
	if n != 1 {
		t.Errorf("на пользователя один наблюдатель: %d", n)
	}
	b.wmu.Lock()
	for _, cancel := range b.watchers {
		cancel()
	}
	b.wmu.Unlock()
}

func TestCommandsEditTheLiveScreenInsteadOfPostingNewMessages(t *testing.T) {
	b := newTestBot()
	b.say("/start") // сообщение пользователя с id 7 удаляется, меню становится живым экраном
	if len(b.tg.sent) != 1 || len(b.tg.deleted) != 1 || b.tg.deleted[0] != 7 {
		t.Fatalf("первый экран: sent=%d deleted=%v", len(b.tg.sent), b.tg.deleted)
	}
	live, _ := b.store.Live(context.Background(), testUser)
	if live.ID == 0 {
		t.Fatal("живое сообщение запомнено")
	}

	b.say("/help")
	b.say("/menu")
	if len(b.tg.sent) != 1 {
		t.Errorf("повторные команды правят то же сообщение: sent=%d", len(b.tg.sent))
	}
	if len(b.tg.edits) != 2 || b.tg.edits[0].MessageID != live.ID || b.tg.edits[1].MessageID != live.ID {
		t.Errorf("правки живого сообщения: %+v", b.tg.edits)
	}
}

func TestButtonOnAnOldMessageRemovesTheStaleLiveScreen(t *testing.T) {
	b := newTestBot()
	b.say("/start")
	live, _ := b.store.Live(context.Background(), testUser)
	b.tg.deleted = nil
	b.press("m", 5, false) // «Меню» на старом сообщении 5
	if len(b.tg.deleted) != 1 || b.tg.deleted[0] != live.ID {
		t.Errorf("устаревший живой экран удалён: %v", b.tg.deleted)
	}
	if now, _ := b.store.Live(context.Background(), testUser); now.ID != 5 {
		t.Errorf("живым стало сообщение с кнопкой: %+v", now)
	}
}

func TestWaitingScreenIsShownBeforeTheSearchRequestStarts(t *testing.T) {
	b := newTestBot()
	b.api.search = &apiclient.SearchPage{Items: []apiclient.SearchItem{{Id: 7, Name: "Solo Leveling", ReleaseStatus: "released"}}}
	var atCall []string
	b.api.onSearch = func() {
		for _, e := range b.tg.edits {
			atCall = append(atCall, e.Text)
		}
		for _, s := range b.tg.sent {
			atCall = append(atCall, s.Text)
		}
	}
	b.say("solo leveling")
	if len(atCall) != 1 || !strings.Contains(atCall[0], "Ищу «solo leveling»") {
		t.Fatalf("к моменту запроса в API на экране уже «Ищу…»: %q", atCall)
	}
	if last := b.tg.edits[len(b.tg.edits)-1]; !strings.Contains(last.Text, "solo leveling") || strings.Contains(last.Text, "Ищу") {
		t.Errorf("затем результаты (запрос в шапке, строки «Результаты…» нет): %q", last.Text)
	}
}

func TestTooShortQueryDoesNotFlashTheWaitingScreen(t *testing.T) {
	b := newTestBot()
	b.api.searchErr = problem("invalid_payload", 400, nil)
	b.say("я")
	for _, e := range b.tg.edits {
		if strings.Contains(e.Text, "Ищу") {
			t.Errorf("для слишком короткого запроса экрана ожидания нет: %q", e.Text)
		}
	}
	for _, s := range b.tg.sent {
		if strings.Contains(s.Text, "Ищу") {
			t.Errorf("для слишком короткого запроса экрана ожидания нет: %q", s.Text)
		}
	}
}

// ---------- карточка настоящей таблицей Telegram (Rich Messages) ----------

func newRichBot() *testBot {
	b := newTestBot()
	b.noRich = false
	return b
}

func TestRichCardIsATelegramTableWithPosterAndKeyboard(t *testing.T) {
	b := newRichBot()
	b.api.card = cardFix(7, nil)
	b.press("t:7:s.1", 50, false) // обычное сообщение списка правится в rich-карточку на месте
	if len(b.tg.riches) != 0 || len(b.tg.photos) != 0 || len(b.tg.sent) != 0 || len(b.tg.deleted) != 0 {
		t.Fatalf("карточка — правка того же сообщения: rich=%d photos=%d sent=%d deleted=%v", len(b.tg.riches), len(b.tg.photos), len(b.tg.sent), b.tg.deleted)
	}
	if len(b.tg.edits) != 1 || b.tg.edits[0].MessageID != 50 || b.tg.edits[0].RichMessage == nil {
		t.Fatalf("правка в rich: %+v", b.tg.edits)
	}
	got := b.tg.edits[0]
	html := got.RichMessage.HTML
	for _, want := range []string{`<img src="https://img.example/sg.jpg"/>`, "<table bordered>", "Врата Штейна", "ТВ", "2011", "Источник: Shikimori", `align="center"`} {
		if !strings.Contains(html, want) {
			t.Errorf("в карточке нет %q:\n%s", want, html)
		}
	}
	if strings.Index(html, "<img") > strings.Index(html, "<table") {
		t.Error("постер идёт перед таблицей")
	}
	if mk, _ := got.ReplyMarkup.(*models.InlineKeyboardMarkup); mk == nil || len(mk.InlineKeyboard) == 0 {
		t.Error("клавиатура приложена к rich-сообщению")
	}
	live, _ := b.store.Live(context.Background(), testUser)
	if !live.Rich || live.ID != 50 {
		t.Errorf("живое сообщение помечено как rich: %+v", live)
	}
}

func TestRichCardTableHasEpisodesAndStatusInSeparateCellsAndRatingOnTheRight(t *testing.T) {
	c := cardFromTitle(cardFix(7, nil))
	html := cardRich("ru", c, "", nil, nil)
	for _, want := range []string{
		`<td align="center">ТВ</td><td align="center">2011</td><td align="center">24 эп.</td><td align="center">вышел</td>`,
		`<td colspan="3" align="center">Источник: Shikimori</td><td align="center">★ 9.1</td>`,
		`<td colspan="4" align="center"><b>Врата Штейна</b></td>`,
	} {
		if !strings.Contains(html, want) {
			t.Errorf("нет %q:\n%s", want, html)
		}
	}
	if strings.Count(html, "<table") != 1 {
		t.Errorf("тайтл не из дневника — одна таблица: %s", html)
	}
	// без числа серий и оценки — прочерки, таблица остаётся прямоугольной
	c.EpisodesTotal, c.EpisodesAired, c.Score = nil, 0, nil
	html = cardRich("ru", c, "", nil, nil)
	if !strings.Contains(html, `<td align="center">—</td><td align="center">вышел</td>`) || !strings.Contains(html, `<td align="center">—</td></tr></table>`) {
		t.Errorf("прочерки: %s", html)
	}
}

// Подпись «Посоветовала Ая» есть и в таблице, и в запасном тексте; у тайтла без совета её нет. У каждого маскота свой род.
func TestCardSaysWhichMascotAdvisedTheTitle(t *testing.T) {
	e := entryFix(7, apiclient.Watching, 14, p(int32(24)))
	if v := cardView("ru", cardFromEntry(e), "m", cardOpts{}); strings.Contains(v.Rich+v.Plain, "Посоветов") {
		t.Errorf("совета не было:\n%s", v.Plain)
	}
	for mascot, want := range map[apiclient.Mascot]string{apiclient.Aya: "Посоветовала Ая", apiclient.Kai: "Посоветовал Кай"} {
		e.AdvisedBy = p(mascot)
		v := cardView("ru", cardFromEntry(e), "m", cardOpts{})
		if !strings.Contains(v.Rich, want) || !strings.Contains(v.Plain, want) {
			t.Errorf("нет «%s»:\n%s\n%s", want, v.Rich, v.Plain)
		}
	}
}

func TestRichDiaryCardHasSeparateTablesForMyDataAndNoteAndEmbeddedEpisodeButtons(t *testing.T) {
	e := entryFix(7, apiclient.Watching, 14, p(int32(24)))
	e.Rating = p(int32(8))
	e.Note = p("первая строка\nвторая <b>")
	v := cardView("ru", cardFromEntry(e), "m", cardOpts{})
	html := v.Rich
	if strings.Count(html, "<table") != 3 {
		t.Fatalf("три таблицы: тайтл, мои данные, заметка:\n%s", html)
	}
	for _, want := range []string{
		// сетка из шести колонок: подпись две, значение три, карандаш одна (узкая)
		`<td colspan="2" align="center"><b>Статус</b></td><td colspan="3" align="center">Смотрю</td><td align="center"><tg-button type="callback_data" data="sm:7:m">Изм.</tg-button></td>`,
		`<td colspan="2" align="center"><b>Прогресс</b></td><td colspan="4" align="center">▰▰▰▰▰▰▱▱▱▱ 14 / 24</td>`,
		`<td colspan="2" align="center"><b>Моя оценка</b></td><td colspan="3" align="center">8 / 10</td><td align="center"><tg-button type="callback_data" data="rm:7:m">Изм.</tg-button></td>`,
		`<tg-button-row align="center"><tg-button type="callback_data" data="pz:7:m">С нуля</tg-button><tg-button type="callback_data" data="p:7:13:m">−1</tg-button><tg-button type="callback_data" data="pn:7:m">Серия</tg-button><tg-button type="callback_data" data="p:7:15:m">+1</tg-button><tg-button type="callback_data" data="ss:7:c:m">Просмотрено</tg-button></tg-button-row>`,
		`<table bordered><tr><th>Заметка <tg-button type="callback_data" data="nt:7:m">Изм.</tg-button></th></tr><tr><td align="center">первая строка<br>вторая &lt;b&gt;</td></tr></table>`,
	} {
		if !strings.Contains(html, want) {
			t.Errorf("нет %q:\n%s", want, html)
		}
	}
	// порядок: таблица тайтла, мои данные, кнопки, заметка
	order := []string{"Врата Штейна", "<b>Статус</b>", "<tg-button-row", "<th>Заметка"}
	last := -1
	for _, m := range order {
		i := strings.Index(html, m)
		if i <= last {
			t.Errorf("порядок блоков нарушен на %q:\n%s", m, html)
		}
		last = i
	}
	// в rich кнопки серий лежат в тексте, в клавиатуре их нет; без rich они первым рядом
	for _, r := range v.Rows {
		for _, b := range r {
			if strings.HasPrefix(b.Data, "p:") {
				t.Errorf("кнопка серии продублирована в клавиатуре: %v", b)
			}
		}
	}
	if len(v.Inline) != 1 || len(v.Inline[0]) != 5 {
		t.Errorf("запасной ряд кнопок серий: %+v", v.Inline)
	}
	// у записи без прогресса нет «−1», а у последней серии нет «+1»
	e0 := entryFix(7, apiclient.Planned, 0, p(int32(24)))
	// пять кнопок на месте всегда: «−1» и «С нуля» у нулевого прогресса не реагируют (nop), а не пропадают
	if h := cardView("ru", cardFromEntry(e0), "m", cardOpts{}).Rich; !strings.Contains(h, `data="nop">−1`) || !strings.Contains(h, `data="nop">С нуля`) || !strings.Contains(h, `data="p:7:1:m">+1`) {
		t.Errorf("прогресс 0: %s", h)
	}
	eEnd := entryFix(7, apiclient.Completed, 24, p(int32(24)))
	if h := cardView("ru", cardFromEntry(eEnd), "m", cardOpts{}).Rich; !strings.Contains(h, `data="nop">+1`) || !strings.Contains(h, `data="p:7:23:m">−1`) || !strings.Contains(h, `data="nop">Просмотрено`) {
		t.Errorf("последняя серия: %s", h)
	}
	// без оценки строки «Моя оценка» нет, без заметки таблицы заметки нет: их добавляют кнопки «Оценить» и «Добавить заметку» под карточкой
	e.Note, e.Rating = nil, nil
	h := cardView("ru", cardFromEntry(e), "m", cardOpts{}).Rich
	if strings.Count(h, "<table") != 2 || strings.Contains(h, "Заметка") || strings.Contains(h, "Моя оценка") || strings.Contains(h, "rm:7:m") {
		t.Errorf("без заметки и оценки их строк нет: %s", h)
	}
}

func TestEditActionsAreCellButtonsInRichAndKeyboardRowsOtherwise(t *testing.T) {
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	v := cardView("ru", cardFromEntry(e), "m", cardOpts{})
	// клавиатура под rich-сообщением: «Добавить заметку» (заметки нет), «Удалить» и «Назад»
	var rich []string
	for _, r := range v.RichMarkup().InlineKeyboard {
		for _, b := range r {
			rich = append(rich, b.Text)
		}
	}
	if strings.Join(rich, "|") != ":star: Оценить|:note: Добавить заметку|:friends: Другу|:trash: Удалить" {
		t.Errorf("клавиатура rich: %v", rich)
	}
	// без rich те же действия — обычные кнопки с подписями, и «−1/+1» первым рядом
	var classic []string
	for _, r := range v.Markup().InlineKeyboard {
		for _, b := range r {
			classic = append(classic, b.Text)
		}
	}
	want := []string{"С нуля", "−1", "Серия", "+1", "Просмотрено", ":status: Статус", ":web: Источник данных", ":star: Оценить", ":note: Добавить заметку", ":friends: Другу", ":trash: Удалить"}
	if strings.Join(classic, "|") != strings.Join(want, "|") {
		t.Errorf("обычная клавиатура: %v", classic)
	}
	// у тайтла не из дневника, на экране поздравления, выбора оценки и статуса карандашей правки записи нет
	// (у карточки тайтла каталога есть карандаш источника данных `so:`: он не про запись)
	for name, s := range map[string]View{
		"new":    cardView("ru", cardFromTitle(cardFix(7, nil)), "m", cardOpts{}),
		"done":   cardView("ru", cardFromEntry(e), "m", cardOpts{JustCompleted: true}),
		"rating": ratingView("ru", cardFromEntry(e), "m"),
		"status": statusView("ru", cardFromEntry(e), "m"),
	} {
		if strings.Contains(strings.ReplaceAll(s.Rich, `data="so:7:m">Изм.`, ""), "Изм.") {
			t.Errorf("%s: карандаши правки записи только на карточке записи: %s", name, s.Rich)
		}
	}
}

func TestDeleteButtonIsRedAndNamedDelete(t *testing.T) {
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	v := cardView("ru", cardFromEntry(e), "m", cardOpts{})
	var found bool
	for _, b := range allButtons(v) {
		if strings.HasPrefix(b.Data, "dl:") {
			found = true
			if b.Text != ":trash: Удалить" || b.Style != "danger" {
				t.Errorf("кнопка удаления: %+v", b)
			}
		}
	}
	if !found {
		t.Fatal("нет кнопки удаления")
	}
	mk := v.RichMarkup()
	var styled bool
	for _, r := range mk.InlineKeyboard {
		for _, b := range r {
			if b.Text == ":trash: Удалить" && b.Style == "danger" {
				styled = true
			}
		}
	}
	if !styled {
		t.Error("стиль danger доходит до клавиатуры")
	}
	cv := confirmView("ru", "diary.confirm_delete", cardFromEntry(e), "diary.btn_yes_delete", actDelYes, "m")
	if cv.Rows[0][0].Text != ":trash: Да, удалить" || cv.Rows[0][0].Style != "danger" {
		t.Errorf("подтверждение: %+v", cv.Rows[0][0])
	}
}

func TestButtonsOnARichCardEditItInPlace(t *testing.T) {
	b := newRichBot()
	b.api.card = cardFix(7, nil)
	e := entryFix(7, apiclient.Planned, 0, p(int32(24)))
	b.api.addRes = &apiclient.CreateResult{Entry: *e, Created: true}
	b.press("t:7:s.1", 50, false)
	live, _ := b.store.Live(context.Background(), testUser)

	b.dispatch(b.ctx(), richCbUpdate("a:7:p:s.1", live.ID))
	if len(b.tg.riches) != 0 || len(b.tg.sent) != 0 {
		t.Fatalf("карточка записи правит то же сообщение, а не шлёт новое: rich=%d sent=%d", len(b.tg.riches), len(b.tg.sent))
	}
	last := b.tg.edits[len(b.tg.edits)-1]
	if last.MessageID != live.ID || last.RichMessage == nil || !strings.Contains(last.RichMessage.HTML, "<td colspan=\"3\" align=\"center\">Запланировано</td>") {
		t.Errorf("правка rich: %+v", last)
	}
}

func TestEveryDiaryScreenIsARichMessage(t *testing.T) {
	b := newRichBot()
	b.say("/start")
	if len(b.tg.riches) != 1 || len(b.tg.sent) != 0 {
		t.Fatalf("меню — rich: rich=%d sent=%d", len(b.tg.riches), len(b.tg.sent))
	}
	html := b.tg.riches[0].RichMessage.HTML
	if !strings.Contains(html, "<p>") || !strings.Contains(html, "Всего: 6") || strings.Contains(html, "\n") {
		t.Errorf("текст меню разложен абзацами: %s", html)
	}
	if mk, _ := b.tg.riches[0].ReplyMarkup.(*models.InlineKeyboardMarkup); mk == nil {
		t.Error("клавиатура меню")
	}
}

func richCbUpdate(data string, msgID int) *models.Update {
	u := cbUpdate(data, msgID, false)
	u.CallbackQuery.Message.Message.RichMessage = &models.RichMessage{}
	return u
}

func TestRichCardFallsBackToTheMonospaceTableWhenTelegramRejectsIt(t *testing.T) {
	b := newRichBot()
	b.api.card = cardFix(7, nil)
	b.tg.richErr = errors.New("Bad Request: unsupported")
	b.tg.editErr = errors.New("Bad Request: unsupported")
	b.press("t:7:s.1", 50, false)
	if len(b.tg.photos) != 1 || len(b.tg.riches) != 0 {
		t.Fatalf("запасная карточка — фото с моноширинной таблицей: photos=%d rich=%d", len(b.tg.photos), len(b.tg.riches))
	}
	if cap := b.tg.photos[0].Caption; !strings.Contains(cap, "┌") || !strings.Contains(cap, "Врата Штейна") {
		t.Errorf("подпись: %q", cap)
	}
}

func TestRichCardEscapesHostileTitles(t *testing.T) {
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e.Title.Name = `A <script> & "B"`
	e.Note = p("1 < 2 && 3 > 2")
	html := cardRich("ru", cardFromEntry(e), "заголовок <b>", nil, nil)
	for _, bad := range []string{"<script>", "1 < 2", "&& 3 >"} {
		if strings.Contains(html, bad) {
			t.Errorf("не экранировано %q:\n%s", bad, html)
		}
	}
	for _, want := range []string{"A &lt;script&gt; &amp; &quot;B&quot;", "<p><b>заголовок &lt;b&gt;</b></p>", `<td align="center">1 &lt; 2 &amp;&amp; 3 &gt; 2</td>`} {
		if !strings.Contains(html, want) {
			t.Errorf("нет %q:\n%s", want, html)
		}
	}
	if n := strings.Count(html, "<table"); n != strings.Count(html, "</table>") || n < 2 {
		t.Errorf("таблицы закрыты: %d открыто, %d закрыто", n, strings.Count(html, "</table>"))
	}
}

func TestRichMessagesCanBeSwitchedOff(t *testing.T) {
	b := newTestBot() // noRich: true
	b.api.card = cardFix(7, nil)
	b.press("t:7:s.1", 50, false)
	if len(b.tg.riches) != 0 || len(b.tg.photos) != 1 {
		t.Errorf("RICH_MESSAGES=false: rich=%d photos=%d", len(b.tg.riches), len(b.tg.photos))
	}
}

func TestImportProgressWatcherUpdatesTheRichMessageInPlace(t *testing.T) {
	b := newRichBot()
	s := &botmw.Session{TelegramID: testUser, ChatID: testUser, Lang: "ru"}
	ref := b.renderQuiet(b.ctx(), s, msgRef{ID: 50, Rich: true}, View{Text: "Загружаю список…"})
	if ref != (msgRef{ID: 50, Rich: true}) || len(b.tg.edits) != 1 || b.tg.edits[0].RichMessage == nil || b.tg.edits[0].Text != "" {
		t.Fatalf("прогресс правится как rich: %+v %+v", ref, b.tg.edits)
	}
	b.tg.editErr = errors.New("Bad Request: message to edit not found")
	if got := b.renderQuiet(b.ctx(), s, msgRef{ID: 50, Rich: true}, View{Text: "x"}); got != (msgRef{}) || len(b.tg.sent)+len(b.tg.riches) != 0 {
		t.Errorf("наблюдатель не шлёт новое сообщение: %+v", got)
	}
}

func TestWatchedAndFromStartButtonsMirrorEachOther(t *testing.T) {
	// в процессе просмотра: активны оба; «Просмотрено» — это статус «completed» (API сам ставит прогресс на максимум), «С нуля» — с подтверждением
	mid := cardView("ru", cardFromEntry(entryFix(7, apiclient.Watching, 14, p(int32(24)))), "m", cardOpts{}).Rich
	for _, want := range []string{`data="ss:7:c:m">Просмотрено`, `data="pz:7:m">С нуля`} {
		if !strings.Contains(mid, want) {
			t.Errorf("нет %q в %s", want, mid)
		}
	}
	// в планах (прогресс 0): сбрасывать нечего — кнопка на месте, но не реагирует; просмотрено — можно
	planned := cardView("ru", cardFromEntry(entryFix(7, apiclient.Planned, 0, p(int32(24)))), "m", cardOpts{}).Rich
	if !strings.Contains(planned, `data="nop">С нуля`) || !strings.Contains(planned, `data="ss:7:c:m">Просмотрено`) {
		t.Errorf("прогресс 0: %s", planned)
	}
	// уже просмотрено: «Просмотрено» не реагирует, вернуться к началу можно
	done := cardView("ru", cardFromEntry(entryFix(7, apiclient.Completed, 24, p(int32(24)))), "m", cardOpts{}).Rich
	if !strings.Contains(done, `data="nop">Просмотрено`) || !strings.Contains(done, `data="pz:7:m">С нуля`) {
		t.Errorf("просмотрено: %s", done)
	}
	// число серий неизвестно — «Просмотрено» всё равно есть (статус, а не номер серии)
	unknown := cardView("ru", cardFromEntry(entryFix(7, apiclient.Watching, 3, nil)), "m", cardOpts{}).Rich
	if !strings.Contains(unknown, "ss:7:c:m") {
		t.Errorf("серий неизвестно: %s", unknown)
	}
}

func TestWatchedSendsTheCompletedStatusAndFromStartAsksBeforeResetting(t *testing.T) {
	b := newTestBot()
	b.api.patchRes = entryFix(7, apiclient.Completed, 24, p(int32(24)))
	b.press("ss:7:c:m", 50, true)
	if len(b.api.patches) != 1 || b.api.patches[0] != (patchCall{7, `{"status":"completed"}`}) {
		t.Fatalf("в тело попадает только статус: %+v", b.api.patches)
	}
	// «С нуля»: сначала подтверждение, запроса на изменение ещё нет
	b2 := newTestBot()
	b2.api.entry = entryFix(7, apiclient.Watching, 14, p(int32(24)))
	b2.press("pz:7:m", 50, true)
	yes := ""
	if n := len(b2.tg.captions); n > 0 {
		if m, ok := b2.tg.captions[n-1].ReplyMarkup.(*models.InlineKeyboardMarkup); ok {
			for _, r := range m.InlineKeyboard {
				for _, bt := range r {
					if bt.Text == "🔁 Да, с нуля" {
						yes = bt.CallbackData
					}
				}
			}
		}
	}
	if len(b2.api.patches) != 0 || yes != "py:7:m" || !strings.Contains(b2.tg.shownText(), "Сбросить прогресс") {
		t.Fatalf("подтверждение: %q %q %+v", b2.tg.shownText(), yes, b2.api.patches)
	}
	// подтверждено: прогресс 0 целевым значением, повтор безопасен
	b2.api.patchRes = entryFix(7, apiclient.Watching, 0, p(int32(24)))
	b2.press("py:7:m", 50, true)
	b2.press("py:7:m", 50, true)
	if len(b2.api.patches) != 2 || b2.api.patches[0] != (patchCall{7, `{"progress":0}`}) || b2.api.patches[0] != b2.api.patches[1] {
		t.Errorf("сброс: %+v", b2.api.patches)
	}
	// испорченные данные не доходят до API
	b3 := newTestBot()
	for _, bad := range []string{"pz:7", "py:7", "pz:x:m"} {
		b3.press(bad, 50, true)
	}
	if len(b3.api.patches) != 0 {
		t.Errorf("испорченные кнопки: %+v", b3.api.patches)
	}
}

func TestNoteTableAppearsWithTheNoteAndTheAddButtonDisappears(t *testing.T) {
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e.Note = nil
	without := cardView("ru", cardFromEntry(e), "m", cardOpts{})
	if strings.Contains(without.Rich, "Заметка") || !strings.Contains(strings.Join(buttonTexts(without.RichMarkup()), "|"), ":note: Добавить заметку") {
		t.Errorf("нет заметки: таблицы нет, кнопка есть: %s", without.Rich)
	}
	// кнопка ведёт туда же, куда карандаш: к вводу заметки
	var add string
	for _, b := range allButtons(without) {
		if b.Text == ":note: Добавить заметку" {
			add = b.Data
		}
	}
	if add != "nt:7:m" {
		t.Errorf("добавить заметку: %q", add)
	}
	e.Note = p("помню с первой серии")
	with := cardView("ru", cardFromEntry(e), "m", cardOpts{})
	if !strings.Contains(with.Rich, `<th>Заметка <tg-button type="callback_data" data="nt:7:m">Изм.</tg-button></th>`) || !strings.Contains(with.Rich, "помню с первой серии") {
		t.Errorf("с заметкой таблица с карандашом: %s", with.Rich)
	}
	if strings.Contains(strings.Join(buttonTexts(with.RichMarkup()), "|"), "Добавить заметку") {
		t.Errorf("после добавления кнопка пропадает: %v", buttonTexts(with.RichMarkup()))
	}
}

func buttonTexts(m *models.InlineKeyboardMarkup) []string {
	var out []string
	for _, r := range m.InlineKeyboard {
		for _, b := range r {
			out = append(out, b.Text)
		}
	}
	return out
}

func TestYummyAnimeImportAsksTheNickAndStartsAJobForIt(t *testing.T) {
	b := newTestBot()
	b.pollEvery = time.Hour
	job := importJob("queued", 0, 0)
	job.Source = "yummyanime"
	b.api.importStartRes = job
	b.press("imy", 50, false)
	if got := b.tg.shownText(); !strings.Contains(got, "ник на YummyAnime") {
		t.Fatalf("просьба ввести ник: %q", got)
	}
	b.say("some_user")
	if len(b.api.importSources) != 1 || b.api.importSources[0] != "yummyanime" || b.api.importStarts[0] != "some_user" {
		t.Fatalf("задача YummyAnime: %v %v", b.api.importSources, b.api.importStarts)
	}
	if got := b.tg.shownText(); !strings.Contains(got, "Импорт из YummyAnime") {
		t.Errorf("прогресс называет источник: %q", got)
	}
}
