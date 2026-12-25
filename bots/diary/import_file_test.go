package main

import (
	"context"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

// docUpdate — пользователь прислал документ (сообщение 8).
func docUpdate(name string, size int64) *models.Update {
	return &models.Update{Message: &models.Message{
		ID: 8, From: &models.User{ID: testUser}, Chat: models.Chat{ID: testUser, Type: models.ChatTypePrivate},
		Document: &models.Document{FileID: "doc-1", FileName: name, FileSize: size},
	}}
}

func (b *testBot) sendDoc(name string, size int64) { b.dispatch(b.ctx(), docUpdate(name, size)) }

// withFile подставляет скачивание файла: тело и ошибка по file_id.
func (b *testBot) withFile(body string, err error) {
	b.files = func(_ context.Context, id string) (io.ReadCloser, error) {
		if id != "doc-1" {
			return nil, errors.New("unexpected file id")
		}
		if err != nil {
			return nil, err
		}
		return io.NopCloser(strings.NewReader(body)), nil
	}
}

func fileJob(status string, errCode string) *apiclient.ImportJob {
	j := importJob(status, 3, 0)
	j.Source = "file"
	j.Username = "animelist.xml"
	if errCode != "" {
		j.Error = &errCode
	}
	return j
}

func TestFileImportAsksForTheDocumentAndPassesItToTheAPI(t *testing.T) {
	b := newTestBot()
	b.pollEvery = 5 * time.Millisecond
	b.api.importStartRes = fileJob("queued", "")
	b.api.importGets = []*apiclient.ImportJob{fileJob("done", "")}
	b.withFile("<myanimelist/>", nil)

	b.press("im", 50, false)
	if !hasData(importSourceView("ru", false), "imf") {
		t.Fatal("на экране выбора нет кнопки «Из файла»")
	}
	b.press("imf", 50, false)
	if got := b.tg.shownText(); !strings.Contains(got, "myanimelist.net/panel.php?go=export") || !strings.Contains(got, "Экспортировать список") {
		t.Fatalf("инструкция по выгрузке: %q", got)
	}
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != fsmFile || fsm.MsgID != 50 {
		t.Fatalf("ждём файл: %+v", fsm)
	}
	b.sendDoc("animelist.xml", 2048)
	if len(b.api.fileBodies) != 1 || string(b.api.fileBodies[0]) != "<myanimelist/>" || b.api.fileNames[0] != "animelist.xml" {
		t.Fatalf("API получил файл: %v %q", b.api.fileNames, b.api.fileBodies)
	}
	if len(b.tg.deleted) != 1 || b.tg.deleted[0] != 8 {
		t.Errorf("документ пользователя убирается из чата: %v", b.tg.deleted)
	}
	if got := b.tg.shownText(); !strings.Contains(got, "Импорт из файла · animelist.xml") {
		t.Errorf("прогресс называет файл: %q", got)
	}
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != "" {
		t.Errorf("ожидание файла снято: %+v", fsm)
	}
	eventually(t, "итоговый отчёт", func() bool {
		return strings.Contains(strings.Join(b.tg.editTexts(), "\n"), "Импорт завершён")
	})
}

func TestAnUnreadableFileShowsItsReasonAndOffersToTryAgain(t *testing.T) {
	cases := []struct{ code, want string }{
		{"file_not_mal_xml", "нужна выгрузка MyAnimeList XML"},
		{"file_not_anime", "выгрузка списка манги"},
		{"file_too_big", "35 000"},
		{"empty_list", "В файле нет аниме"},
	}
	for _, c := range cases {
		b := newTestBot()
		b.api.importStartRes = fileJob("failed", c.code)
		b.withFile("x", nil)
		b.press("imf", 50, false)
		b.sendDoc("a.xml", 10)
		if got := b.tg.shownText(); !strings.Contains(got, c.want) {
			t.Errorf("%s: %q", c.code, got)
		}
		if !strings.Contains(sprintMarkup(b.tg.edits[len(b.tg.edits)-1].ReplyMarkup), "imf") {
			t.Errorf("%s: кнопка «Повторить» ведёт к загрузке файла", c.code)
		}
		if b.api.called("ImportGet") != 0 {
			t.Errorf("%s: у законченной задачи нет наблюдателя", c.code)
		}
	}
}

func TestADocumentOutsideTheFileScreenIsIgnoredAndABigOneKeepsWaiting(t *testing.T) {
	b := newTestBot()
	b.withFile("x", nil)
	b.sendDoc("random.xml", 10)
	if b.api.called("ImportStartFile") != 0 || b.tg.sentCount() != 0 || len(b.tg.edits) != 0 {
		t.Error("чужой документ игнорируется")
	}
	b.press("imf", 50, false)
	b.sendDoc("huge.xml", maxImportFile+1)
	if b.api.called("ImportStartFile") != 0 || !strings.Contains(b.tg.shownText(), "слишком большой") {
		t.Errorf("большой файл не уходит в API: %q", b.tg.shownText())
	}
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != fsmFile {
		t.Errorf("после отказа бот ждёт другой файл: %+v", fsm)
	}
}

func TestFileImportReactsToDownloadFailureLimitAndRunningImport(t *testing.T) {
	// скачать не удалось: можно прислать снова
	b := newTestBot()
	b.withFile("", errors.New("telegram down"))
	b.press("imf", 50, false)
	b.sendDoc("a.xml", 10)
	if !strings.Contains(b.tg.shownText(), "Не удалось скачать файл") || b.api.called("ImportStartFile") != 0 {
		t.Errorf("%q", b.tg.shownText())
	}
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != fsmFile {
		t.Errorf("ожидание файла сохраняется: %+v", fsm)
	}
	// нет Pro: экран тарифа, как у импорта по нику
	b = newTestBot()
	b.withFile("x", nil)
	b.api.importStartErr = problem("feature_disabled", 403, map[string]any{"feature": "diary.import"})
	b.press("imf", 50, false)
	b.sendDoc("a.xml", 10)
	if !strings.Contains(b.tg.shownText(), "Pro") {
		t.Errorf("экран Pro: %q", b.tg.shownText())
	}
	// уже идёт другой импорт: его прогресс
	b = newTestBot()
	b.pollEvery = time.Hour
	b.withFile("x", nil)
	b.api.importStartErr = problem("conflict", 409, nil)
	b.api.importActive = importJob("running", 10, 4)
	b.press("imf", 50, false)
	b.sendDoc("a.xml", 10)
	if !strings.Contains(b.tg.shownText(), "4 / 10") {
		t.Errorf("прогресс идущего импорта: %q", b.tg.shownText())
	}
	// предел размера на стороне API (413) — тоже подсказка и ожидание нового файла
	b = newTestBot()
	b.withFile("x", nil)
	b.api.importStartErr = &apiclient.APIError{Status: 413, Code: "unknown"}
	b.press("imf", 50, false)
	b.sendDoc("a.xml", 10)
	if !strings.Contains(b.tg.shownText(), "слишком большой") {
		t.Errorf("413: %q", b.tg.shownText())
	}
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != fsmFile {
		t.Errorf("после 413 бот ждёт другой файл: %+v", fsm)
	}
}

func TestTelegramFilesDownloadsByFileIDAndHidesTheTokenInErrors(t *testing.T) {
	const token = "123:SECRET"
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/bot" + token + "/getFile":
			_, _ = io.WriteString(w, `{"ok":true,"result":{"file_id":"doc-1","file_path":"documents/a.xml"}}`)
		case "/file/bot" + token + "/documents/a.xml":
			_, _ = io.WriteString(w, "<myanimelist/>")
		default:
			http.NotFound(w, r)
		}
	}))
	defer srv.Close()
	tg, err := bot.New(token, bot.WithServerURL(srv.URL), bot.WithSkipGetMe())
	if err != nil {
		t.Fatal(err)
	}
	fetch := telegramFiles(tg, srv.Client())
	body, err := fetch(context.Background(), "doc-1")
	if err != nil {
		t.Fatal(err)
	}
	data, _ := io.ReadAll(body)
	_ = body.Close()
	if string(data) != "<myanimelist/>" {
		t.Errorf("тело файла: %q", data)
	}
	// сервер недоступен: в тексте ошибки нет токена (она попадает в журнал)
	srv.Close()
	_, err = fetch(context.Background(), "doc-1")
	if err == nil || strings.Contains(err.Error(), "SECRET") {
		t.Errorf("ошибка без токена: %v", err)
	}
}
