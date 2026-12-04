package main

import (
	"context"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// maxImportFile — предел файла списка: больше Telegram не отдаёт ботам (getFile), столько же принимает API.
const maxImportFile = 20 * 1024 * 1024

// fileDownloadTimeout — предел скачивания файла списка у Telegram (20 МБ).
const fileDownloadTimeout = 2 * time.Minute

// FileFetcher скачивает файл, присланный боту, по его file_id (в боте — getFile и ссылка загрузки Bot API; в тестах — заглушка).
type FileFetcher func(ctx context.Context, fileID string) (io.ReadCloser, error)

// telegramFiles — FileFetcher поверх Bot API. Ссылка загрузки содержит токен бота и дальше этой функции не уходит.
func telegramFiles(tg *bot.Bot, client *http.Client) FileFetcher {
	return func(ctx context.Context, fileID string) (io.ReadCloser, error) {
		f, err := tg.GetFile(ctx, &bot.GetFileParams{FileID: fileID})
		if err != nil {
			return nil, fmt.Errorf("get file: %w", err)
		}
		req, err := http.NewRequestWithContext(ctx, http.MethodGet, tg.FileDownloadLink(f), nil)
		if err != nil {
			return nil, fmt.Errorf("download request: %w", err)
		}
		resp, err := client.Do(req)
		if err != nil {
			return nil, fmt.Errorf("download: %w", stripURL(err))
		}
		if resp.StatusCode != http.StatusOK {
			_ = resp.Body.Close()
			return nil, fmt.Errorf("download: status %d", resp.StatusCode)
		}
		return resp.Body, nil
	}
}

// stripURL убирает из ошибки http-клиента адрес запроса: в нём токен бота, а ошибки попадают в журнал.
func stripURL(err error) error {
	var ue *url.Error
	if errors.As(err, &ue) {
		return ue.Err
	}
	return err
}

// askFile: выбран импорт из файла — объясняем, где взять файл, и ждём документ в чате.
func (b *Bot) askFile(ctx context.Context, s *botmw.Session, cur msgRef) {
	ref := b.render(ctx, s, cur, importAskView(s.Lang, importFileSource))
	_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmFile, MsgID: ref.ID, Arg: importFileSource})
}

// onDocument: пришёл документ. Файл списка принимается, только если бот его ждёт (экран «Из файла»): чужие документы молча игнорируются.
func (b *Bot) onDocument(ctx context.Context, s *botmw.Session, m *models.Message) {
	fsm, _ := b.store.FSM(ctx, s.TelegramID)
	if fsm.Kind != fsmFile {
		return
	}
	b.startFileImport(ctx, s, m, fsm)
}

// startFileImport скачивает документ и отдаёт его API: разбор и ошибки файла (не MAL XML, не аниме, пустой, слишком большой) приходят задачей
// `failed` с кодом, поэтому ответ рисует тот же экран, что и у импорта по нику.
func (b *Bot) startFileImport(ctx context.Context, s *botmw.Session, m *models.Message, fsm FSM) {
	b.screen().Forget(ctx, s.ChatID, m.ID)
	cur := b.liveOr(ctx, s, fsm.MsgID)
	doc := m.Document
	if doc.FileSize > maxImportFile {
		b.render(ctx, s, cur, b.importFileProblem(s.Lang, "diary.import_err_file_too_big")) // ожидание файла сохраняется
		return
	}
	if b.files == nil {
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.render(ctx, s, cur, b.importFileProblem(s.Lang, "diary.import_err_generic"))
		return
	}
	body, err := b.files(ctx, doc.FileID)
	if err != nil {
		b.log.Warn("import file download", "err", err)
		b.render(ctx, s, cur, b.importFileProblem(s.Lang, "diary.import_err_file_download")) // можно прислать ещё раз
		return
	}
	defer func() { _ = body.Close() }()
	// на один байт больше предела: файл, который Telegram не должен был отдать, API всё равно отвергнет как слишком большой
	job, err := b.api.ImportStartFile(ctx, doc.FileName, io.LimitReader(body, maxImportFile+1))
	if err != nil {
		b.importStartFailed(ctx, s, cur, err)
		return
	}
	b.importStarted(ctx, s, cur, job)
}

// importFileProblem — сообщение о неудаче с файлом и кнопкой «Отмена»: бот продолжает ждать другой файл.
func (b *Bot) importFileProblem(lang, key string) View {
	return View{Text: i18n.T(lang, key), Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_cancel"), actImport))}}
}
