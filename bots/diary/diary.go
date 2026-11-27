package main

import (
	"context"
	"log/slog"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

// HubAPI — то, что бот использует от клиента хаба. Реализация — *apiclient.Hub; в тестах подставляется заглушка.
// Бот не принимает решений о состоянии дневника: все правила (потолок прогресса, автозавершение, лимит) — в API.
type HubAPI interface {
	botmw.API
	RegisterSelf(ctx context.Context, username string) (*apiclient.BotInfo, error)
	Search(ctx context.Context, q string, limit, offset int64) (*apiclient.SearchPage, error)
	Title(ctx context.Context, id int64) (*apiclient.TitleCard, error)
	DiarySummary(ctx context.Context) (*apiclient.Summary, error)
	DiaryList(ctx context.Context, status *apiclient.Status, sort apiclient.Sort, cursor string, limit int64) (*apiclient.EntryPage, error)
	DiaryAdd(ctx context.Context, req apiclient.CreateEntry) (*apiclient.CreateResult, error)
	DiaryEntry(ctx context.Context, titleID int64) (*apiclient.Entry, error)
	DiaryPatch(ctx context.Context, titleID int64, p apiclient.EntryPatch) (*apiclient.Entry, error)
	DiaryDelete(ctx context.Context, titleID int64) error
	DiaryStats(ctx context.Context, period apiclient.Period) (*apiclient.Stats, error)
	DiarySettings(ctx context.Context) (*apiclient.DiarySettings, error)
	DiarySetSettings(ctx context.Context, listPublic, notifyNewEpisodes bool) (*apiclient.DiarySettings, error)
	ImportStart(ctx context.Context, username string) (*apiclient.ImportJob, error)
	ImportGet(ctx context.Context, id string) (*apiclient.ImportJob, error)
	ImportActive(ctx context.Context) (*apiclient.ImportJob, error)
}

// Telegram — методы Bot API, которые использует бот (их реализует *bot.Bot).
type Telegram interface {
	SendMessage(ctx context.Context, p *bot.SendMessageParams) (*models.Message, error)
	SendPhoto(ctx context.Context, p *bot.SendPhotoParams) (*models.Message, error)
	EditMessageText(ctx context.Context, p *bot.EditMessageTextParams) (*models.Message, error)
	EditMessageCaption(ctx context.Context, p *bot.EditMessageCaptionParams) (*models.Message, error)
	DeleteMessage(ctx context.Context, p *bot.DeleteMessageParams) (bool, error)
	AnswerCallbackQuery(ctx context.Context, p *bot.AnswerCallbackQueryParams) (bool, error)
}

type Bot struct {
	api   HubAPI
	tg    Telegram
	store Store
	mw    *botmw.Middleware
	log   *slog.Logger

	// bg — контекст жизни бота для фоновых обновлений прогресса импорта; pollEvery — как часто их обновлять.
	bg        context.Context
	pollEvery time.Duration
	wmu       sync.Mutex
	watchers  map[int64]context.CancelFunc
}

// options собирает опции Telegram-клиента; одна сборка и в main, и в тестах.
func (b *Bot) options(extra ...bot.Option) []bot.Option {
	opts := []bot.Option{
		bot.WithSkipGetMe(),
		bot.WithErrorsHandler(func(err error) { b.log.Error("telegram", "err", err) }),
		bot.WithAllowedUpdates(botmw.AllowedUpdates),
		bot.WithMiddlewares(b.mw.Wrap),
		bot.WithDefaultHandler(func(ctx context.Context, _ *bot.Bot, u *models.Update) { b.dispatch(ctx, u) }),
	}
	return append(opts, extra...)
}

func (b *Bot) dispatch(ctx context.Context, u *models.Update) {
	switch {
	case u.CallbackQuery != nil:
		b.onCallback(ctx, u.CallbackQuery)
	case u.Message != nil:
		b.onMessage(ctx, u.Message)
	}
}

// ---------- показ экрана ----------

// msgRef — сообщение, которое правим: id и является ли оно фото (фото и текст друг в друга не правятся).
type msgRef struct {
	ID    int
	Photo bool
}

func refOf(m *models.Message) msgRef {
	if m == nil {
		return msgRef{}
	}
	return msgRef{ID: m.ID, Photo: len(m.Photo) > 0}
}

func isNotModified(err error) bool {
	return err != nil && strings.Contains(err.Error(), "message is not modified")
}

func (b *Bot) deleteMsg(ctx context.Context, chat int64, id int) {
	if id == 0 {
		return
	}
	if _, err := b.tg.DeleteMessage(ctx, &bot.DeleteMessageParams{ChatID: chat, MessageID: id}); err != nil {
		b.log.Debug("delete message", "err", err)
	}
}

func (b *Bot) sendText(ctx context.Context, s *botmw.Session, v View) msgRef {
	p := &bot.SendMessageParams{ChatID: s.ChatID, Text: fitText(v.Text, maxText)}
	if len(v.Rows) > 0 {
		p.ReplyMarkup = v.Markup()
	}
	m, err := b.tg.SendMessage(ctx, p)
	if err != nil {
		b.log.Error("send message", "request_id", s.RequestID, "err", err)
		return msgRef{}
	}
	return refOf(m)
}

// photoSource выбирает, что отправить как фото: закешированный file_id, иначе URL; пусто — без картинки.
func (b *Bot) photoSource(ctx context.Context, v View) (src string, cached bool) {
	if v.Poster == "" {
		return "", false
	}
	if bad, _ := b.store.PosterBad(ctx, v.TitleID); bad {
		return "", false
	}
	if id, _ := b.store.FileID(ctx, v.TitleID); id != "" {
		return id, true
	}
	return v.Poster, false
}

// render показывает экран «живым» сообщением: в ответ на кнопку правит то же сообщение, а если тип сообщения меняется
// (текст ↔ фото) или правка невозможна, удаляет старое и отправляет новое. Возвращает итоговое сообщение.
// Постер, который Telegram не смог получить, заменяется текстовой карточкой и запоминается как плохой.
func (b *Bot) render(ctx context.Context, s *botmw.Session, cur msgRef, v View) msgRef {
	src, cached := b.photoSource(ctx, v)
	if src == "" {
		v.Text = fitText(v.Text, maxText)
		if cur.ID != 0 && !cur.Photo {
			p := &bot.EditMessageTextParams{ChatID: s.ChatID, MessageID: cur.ID, Text: v.Text}
			if len(v.Rows) > 0 {
				p.ReplyMarkup = v.Markup()
			}
			m, err := b.tg.EditMessageText(ctx, p)
			if err == nil {
				return refOf(m)
			}
			if isNotModified(err) {
				return cur
			}
			b.log.Warn("edit message failed, sending a new one", "request_id", s.RequestID, "err", err)
		}
		b.deleteMsg(ctx, s.ChatID, cur.ID)
		return b.sendText(ctx, s, v)
	}

	v.Text = fitText(v.Text, maxCaption)
	if cur.ID != 0 && cur.Photo {
		m, err := b.tg.EditMessageCaption(ctx, &bot.EditMessageCaptionParams{
			ChatID: s.ChatID, MessageID: cur.ID, Caption: v.Text, ReplyMarkup: v.Markup(),
		})
		if err == nil {
			return refOf(m)
		}
		if isNotModified(err) {
			return cur
		}
		b.log.Warn("edit caption failed, sending a new one", "request_id", s.RequestID, "err", err)
	}
	b.deleteMsg(ctx, s.ChatID, cur.ID)
	m, err := b.tg.SendPhoto(ctx, &bot.SendPhotoParams{
		ChatID: s.ChatID, Photo: &models.InputFileString{Data: src}, Caption: v.Text, ReplyMarkup: v.Markup(),
	})
	if err != nil {
		// Telegram не смог получить картинку по ссылке (или file_id устарел): показываем текстовую карточку.
		b.log.Warn("send photo failed, falling back to text", "request_id", s.RequestID, "title_id", v.TitleID, "err", err)
		_ = b.store.MarkPosterBad(ctx, v.TitleID)
		v.Text = fitText(v.Text, maxText)
		return b.sendText(ctx, s, v)
	}
	if !cached && len(m.Photo) > 0 {
		_ = b.store.SetFileID(ctx, v.TitleID, m.Photo[len(m.Photo)-1].FileID)
	}
	return refOf(m)
}

func (b *Bot) answer(ctx context.Context, id, text string) {
	if _, err := b.tg.AnswerCallbackQuery(ctx, &bot.AnswerCallbackQueryParams{CallbackQueryID: id, Text: text}); err != nil {
		b.log.Debug("answer callback", "err", err)
	}
}

// ---------- ошибки ----------

// failView — дружелюбное сообщение вместо технических деталей; подробности только в лог (с идентификатором запроса).
func (b *Bot) failView(s *botmw.Session, err error, back string) View {
	key := "diary.err_generic"
	if ae, ok := apiclient.AsAPIError(err); ok {
		switch ae.Code {
		case "not_found":
			key = "diary.err_not_found"
		case "rate_limited":
			key = "diary.err_rate_limit"
		}
	}
	b.log.Warn("api call failed", "request_id", s.RequestID, "err", err)
	rows := [][]Button{toMenu(s.Lang)}
	if back != "" {
		rows = [][]Button{row(Button{Text: i18n.T(s.Lang, "diary.btn_back"), Data: backCallback(back)}), toMenu(s.Lang)}
	}
	return simpleView(i18n.T(s.Lang, key), rows...)
}

func rowsFromMarkup(m *models.InlineKeyboardMarkup) [][]Button {
	if m == nil {
		return nil
	}
	var rows [][]Button
	for _, r := range m.InlineKeyboard {
		var out []Button
		for _, bt := range r {
			out = append(out, Button{Text: bt.Text, Data: bt.CallbackData, URL: bt.URL})
		}
		rows = append(rows, out)
	}
	return rows
}

// limitView — лимит исчерпан или фича недоступна: общий хелпер хаба («Купить Pro») плюс возврат.
func (b *Bot) limitView(ctx context.Context, s *botmw.Session, ae *apiclient.APIError, back string) View {
	var text string
	var kb *models.InlineKeyboardMarkup
	if ae.Code == "feature_disabled" {
		text, kb = b.mw.FeatureUnavailable(ctx, s.Lang, ae)
	} else {
		text, kb = b.mw.LimitExhausted(ctx, s.Lang, ae)
	}
	rows := rowsFromMarkup(kb)
	rows = append(rows, row(Button{Text: i18n.T(s.Lang, "diary.btn_back"), Data: backCallback(back)}), toMenu(s.Lang))
	return simpleView(text, rows...)
}

// ---------- сообщения ----------

func (b *Bot) onMessage(ctx context.Context, m *models.Message) {
	s := botmw.SessionFrom(ctx)
	if s == nil {
		return
	}
	text := strings.TrimSpace(m.Text)
	if strings.HasPrefix(text, "/") {
		cmd, args, _ := strings.Cut(text, " ")
		cmd, _, _ = strings.Cut(cmd, "@")
		b.onCommand(ctx, s, cmd, strings.TrimSpace(args))
		return
	}
	if text == "" {
		return
	}
	fsm, _ := b.store.FSM(ctx, s.TelegramID)
	switch fsm.Kind {
	case fsmNote:
		b.saveNote(ctx, s, m, fsm, text)
	case fsmNick:
		b.startImport(ctx, s, m, fsm, text)
	default:
		// Ждём поиск или ничего не ждём: любой текст — это поиск по названию.
		b.deleteMsg(ctx, s.ChatID, m.ID)
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.runSearch(ctx, s, msgRef{ID: fsm.MsgID}, text)
	}
}

func (b *Bot) onCommand(ctx context.Context, s *botmw.Session, cmd, args string) {
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	switch cmd {
	case "/start", "/menu":
		b.showMenu(ctx, s, msgRef{})
	case "/search":
		if args != "" {
			b.runSearch(ctx, s, msgRef{}, args)
			return
		}
		b.askSearch(ctx, s, msgRef{})
	case "/list":
		b.showList(ctx, s, msgRef{}, "w", "r", 1)
	case "/stats":
		b.showStats(ctx, s, msgRef{}, "a")
	case "/import":
		b.showImport(ctx, s, msgRef{})
	case "/help":
		b.render(ctx, s, msgRef{}, helpView(s.Lang))
	default:
		b.showMenu(ctx, s, msgRef{})
	}
}

// ---------- кнопки ----------

func (b *Bot) onCallback(ctx context.Context, q *models.CallbackQuery) {
	s := botmw.SessionFrom(ctx)
	if s == nil {
		return
	}
	cur := refOf(q.Message.Message)
	cb, ok := parseCallback(q.Data)
	if !ok {
		// Протухшая или испорченная кнопка: не падаем, говорим об этом и возвращаем в меню.
		b.answer(ctx, q.ID, i18n.T(s.Lang, "diary.stale_button"))
		b.showMenu(ctx, s, cur)
		return
	}
	toast := b.route(ctx, s, cur, cb)
	b.answer(ctx, q.ID, toast)
}

// route выполняет действие кнопки; возвращает текст всплывающей подсказки (может быть пустым).
func (b *Bot) route(ctx context.Context, s *botmw.Session, cur msgRef, cb callback) string {
	switch cb.Action {
	case actMenu:
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.showMenu(ctx, s, cur)
	case actHelp:
		b.render(ctx, s, cur, helpView(s.Lang))
	case actList:
		page, ok := cb.Int(2)
		if _, known := statusCodes[cb.Arg(0)]; !known || !ok || (cb.Arg(1) != "r" && cb.Arg(1) != "n") {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.showList(ctx, s, cur, cb.Arg(0), cb.Arg(1), page)
	case actSearchAsk:
		b.askSearch(ctx, s, cur)
	case actSearchPg:
		page, _ := cb.Int(0)
		b.showSearchPage(ctx, s, cur, max(page, 1))
	case actTitle:
		return b.showCard(ctx, s, cur, cb.TitleID(0), cb.Arg(1), cardOpts{})
	case actAdd:
		return b.addEntry(ctx, s, cur, cb.TitleID(0), cb.Arg(1), cb.Arg(2))
	case actProgress:
		n, ok := cb.Int(1)
		if !ok || n < 0 {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		return b.setProgress(ctx, s, cur, cb.TitleID(0), int32(n), cb.Arg(2))
	case actStatusMenu:
		b.pickStatus(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actStatusSet:
		return b.setStatus(ctx, s, cur, cb.TitleID(0), cb.Arg(1), cb.Arg(2), false)
	case actStatusYes:
		return b.setStatus(ctx, s, cur, cb.TitleID(0), "p", cb.Arg(1), true)
	case actRateMenu:
		b.pickRating(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actRateSet:
		n, ok := cb.Int(1)
		if !ok || n < 0 || n > 10 {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		return b.setRating(ctx, s, cur, cb.TitleID(0), n, cb.Arg(2))
	case actNoteAsk:
		b.askNote(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actNoteClear:
		return b.patchAndShow(ctx, s, cur, cb.TitleID(0), apiclient.EntryPatch{Note: apiclient.Clear[string]()}, cb.Arg(1), "")
	case actDelAsk:
		b.askDelete(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actDelYes:
		return b.deleteEntry(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actStats:
		if cb.Arg(0) != "a" && cb.Arg(0) != "y" {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		b.showStats(ctx, s, cur, cb.Arg(0))
	case actSettings:
		b.showSettings(ctx, s, cur)
	case actImport:
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.showImport(ctx, s, cur)
	case actImportSrc:
		ref := b.render(ctx, s, cur, importAskView(s.Lang))
		_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmNick, MsgID: ref.ID})
	case actImportSoon:
		return i18n.T(s.Lang, "diary.import_soon")
	case actImportRef:
		b.refreshImport(ctx, s, cur, cb.Arg(0))
	case actSetFlag:
		if (cb.Arg(0) != "p" && cb.Arg(0) != "n") || (cb.Arg(1) != "0" && cb.Arg(1) != "1") {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		b.setFlag(ctx, s, cur, cb.Arg(0), cb.Arg(1) == "1")
	}
	return ""
}

// ---------- экраны ----------

func (b *Bot) showMenu(ctx context.Context, s *botmw.Session, cur msgRef) {
	sum, err := b.api.DiarySummary(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, menuView(s.Lang, sum))
}

func (b *Bot) askSearch(ctx context.Context, s *botmw.Session, cur msgRef) {
	ref := b.render(ctx, s, cur, searchPromptView(s.Lang))
	_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmSearch, MsgID: ref.ID})
}

func (b *Bot) runSearch(ctx context.Context, s *botmw.Session, cur msgRef, query string) {
	_ = b.store.SetQuery(ctx, s.TelegramID, query)
	b.showSearchPage(ctx, s, cur, 1)
}

func (b *Bot) showSearchPage(ctx context.Context, s *botmw.Session, cur msgRef, page int) {
	q, _ := b.store.Query(ctx, s.TelegramID)
	if q == "" {
		b.render(ctx, s, cur, searchPromptView(s.Lang))
		_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmSearch, MsgID: cur.ID})
		return
	}
	res, err := b.api.Search(ctx, q, perPage, int64((page-1)*perPage))
	if err != nil {
		if apiclient.IsCode(err, "invalid_payload") {
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.search_short"), row(btn(i18n.T(s.Lang, "diary.btn_search"), actSearchAsk)), toMenu(s.Lang)))
			return
		}
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, searchResultsView(s.Lang, q, res, page))
}

func (b *Bot) showList(ctx context.Context, s *botmw.Session, cur msgRef, code, sortCode string, page int) {
	var status *apiclient.Status
	if name := statusCodes[code]; name != "" {
		st := apiclient.Status(name)
		status = &st
	}
	sort := apiclient.Recent
	if sortCode == "n" {
		sort = apiclient.Name
	}
	viewKey := code + "." + sortCode
	cursor := ""
	if page > 1 {
		c, ok, _ := b.store.Cursor(ctx, s.TelegramID, viewKey, page)
		if !ok {
			page = 1 // курсор протух: начинаем с первой страницы
		}
		cursor = c
	}
	res, err := b.api.DiaryList(ctx, status, sort, cursor, perPage)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	if res.NextCursor != nil {
		_ = b.store.SetCursor(ctx, s.TelegramID, viewKey, page+1, *res.NextCursor)
	}
	sum, _ := b.api.DiarySummary(ctx) // счётчики во вкладках; без них список всё равно показываем
	st := ""
	if status != nil {
		st = string(*status)
	}
	b.render(ctx, s, cur, listView(s.Lang, st, sortCode, page, res, sum))
}

func (b *Bot) showCard(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string, o cardOpts) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	card, err := b.api.Title(ctx, id)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.render(ctx, s, cur, cardView(s.Lang, cardFromTitle(card), back, o))
	return ""
}

// entryView рисует карточку из ответа дневника; completed_now → поздравление и сетка оценки.
func (b *Bot) entryView(s *botmw.Session, e *apiclient.Entry, back string) View {
	return cardView(s.Lang, cardFromEntry(e), back, cardOpts{JustCompleted: e.CompletedNow})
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
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.err_entry_gone"), toMenu(s.Lang)))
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
	b.render(ctx, s, cur, b.entryView(s, &res.Entry, back))
	return i18n.T(s.Lang, "diary.added_toast")
}

func (b *Bot) patchAndShow(ctx context.Context, s *botmw.Session, cur msgRef, id int64, p apiclient.EntryPatch, back, toast string) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	e, err := b.api.DiaryPatch(ctx, id, p)
	if err != nil {
		return b.entryFailed(ctx, s, cur, err, back)
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.render(ctx, s, cur, b.entryView(s, e, back))
	return toast
}

func (b *Bot) setProgress(ctx context.Context, s *botmw.Session, cur msgRef, id int64, target int32, back string) string {
	return b.patchAndShow(ctx, s, cur, id, apiclient.EntryPatch{Progress: &target}, back, "")
}

func (b *Bot) setRating(ctx context.Context, s *botmw.Session, cur msgRef, id int64, n int, back string) string {
	p := apiclient.EntryPatch{Rating: apiclient.Clear[int32]()}
	if n > 0 {
		p.Rating = apiclient.Value(int32(n))
	}
	return b.patchAndShow(ctx, s, cur, id, p, back, "")
}

func (b *Bot) pickStatus(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) {
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		b.entryFailed(ctx, s, cur, err, back)
		return
	}
	b.render(ctx, s, cur, statusView(s.Lang, cardFromEntry(e), back))
}

// setStatus: возврат в «Запланировано» обнуляет прогресс и оценку, поэтому при их наличии просим подтверждение.
func (b *Bot) setStatus(ctx context.Context, s *botmw.Session, cur msgRef, id int64, st, back string, confirmed bool) string {
	name := statusCodes[st]
	if id == 0 || name == "" {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	if st == "p" && !confirmed {
		e, err := b.api.DiaryEntry(ctx, id)
		if err != nil {
			return b.entryFailed(ctx, s, cur, err, back)
		}
		if e.Progress > 0 || e.Rating != nil {
			b.render(ctx, s, cur, confirmView(s.Lang, "diary.confirm_planned", cardFromEntry(e), "diary.btn_yes_reset", actStatusYes, back))
			return ""
		}
	}
	status := apiclient.Status(name)
	return b.patchAndShow(ctx, s, cur, id, apiclient.EntryPatch{Status: &status}, back, "")
}

func (b *Bot) pickRating(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) {
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		b.entryFailed(ctx, s, cur, err, back)
		return
	}
	b.render(ctx, s, cur, ratingView(s.Lang, cardFromEntry(e), back))
}

func (b *Bot) askNote(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) {
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		b.entryFailed(ctx, s, cur, err, back)
		return
	}
	ref := b.render(ctx, s, cur, notePromptView(s.Lang, cardFromEntry(e), back))
	_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmNote, MsgID: ref.ID, TitleID: id, Back: back})
}

// saveNote: пришёл текст заметки. Длину проверяет API; слишком длинную просим сократить, ожидание сохраняется.
func (b *Bot) saveNote(ctx context.Context, s *botmw.Session, m *models.Message, fsm FSM, text string) {
	e, err := b.api.DiaryPatch(ctx, fsm.TitleID, apiclient.EntryPatch{Note: apiclient.Value(text)})
	if err != nil {
		if apiclient.IsCode(err, "invalid_payload") {
			b.deleteMsg(ctx, s.ChatID, m.ID)
			b.render(ctx, s, msgRef{ID: fsm.MsgID}, simpleView(i18n.T(s.Lang, "diary.note_too_long"),
				row(btn(i18n.T(s.Lang, "diary.btn_cancel"), actTitle, strconv.FormatInt(fsm.TitleID, 10), fsm.Back))))
			return
		}
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.entryFailed(ctx, s, msgRef{ID: fsm.MsgID}, err, fsm.Back)
		return
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.deleteMsg(ctx, s.ChatID, m.ID)
	b.render(ctx, s, msgRef{ID: fsm.MsgID}, b.entryView(s, e, fsm.Back))
}

func (b *Bot) askDelete(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) {
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		b.entryFailed(ctx, s, cur, err, back)
		return
	}
	b.render(ctx, s, cur, confirmView(s.Lang, "diary.confirm_delete", cardFromEntry(e), "diary.btn_yes_delete", actDelYes, back))
}

func (b *Bot) deleteEntry(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	if err := b.api.DiaryDelete(ctx, id); err != nil && !apiclient.IsCode(err, "not_found") {
		return b.entryFailed(ctx, s, cur, err, back)
	}
	// Запись убрана (или уже была убрана): возвращаемся туда, откуда пришли.
	next, ok := parseCallback(backCallback(back))
	if !ok {
		next = callback{Action: actMenu}
	}
	b.route(ctx, s, cur, next)
	return i18n.T(s.Lang, "diary.removed_toast")
}

func (b *Bot) showStats(ctx context.Context, s *botmw.Session, cur msgRef, period string) {
	p := apiclient.All
	if period == "y" {
		p = apiclient.Year
	}
	st, err := b.api.DiaryStats(ctx, p)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, statsView(s.Lang, st))
}

func (b *Bot) showSettings(ctx context.Context, s *botmw.Session, cur msgRef) {
	st, err := b.api.DiarySettings(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, settingsView(s.Lang, st, b.mw.HubLink(ctx, botmw.StartParams{From: "diary"})))
}

// setFlag выставляет один флаг в абсолютное значение; второй сохраняется как есть.
func (b *Bot) setFlag(ctx context.Context, s *botmw.Session, cur msgRef, which string, on bool) {
	st, err := b.api.DiarySettings(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	public, notify := st.ListPublic, st.NotifyNewEpisodes
	if which == "p" {
		public = on
	} else {
		notify = on
	}
	st, err = b.api.DiarySetSettings(ctx, public, notify)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, settingsView(s.Lang, st, b.mw.HubLink(ctx, botmw.StartParams{From: "diary"})))
}

// ---------- импорт ----------

func (b *Bot) buyProRows(ctx context.Context, s *botmw.Session) [][]Button {
	return rowsFromMarkup(b.mw.BuyProKeyboard(ctx, s.Lang))
}

// showImport: идёт импорт — показываем его прогресс, иначе предлагаем выбрать источник.
func (b *Bot) showImport(ctx context.Context, s *botmw.Session, cur msgRef) {
	job, err := b.api.ImportActive(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	if job == nil {
		b.render(ctx, s, cur, importSourceView(s.Lang))
		return
	}
	ref := b.render(ctx, s, cur, importView(s.Lang, job, b.buyProRows(ctx, s)))
	b.watchImport(ctx, s, ref, job.Id.String())
}

func (b *Bot) refreshImport(ctx context.Context, s *botmw.Session, cur msgRef, id string) {
	job, err := b.api.ImportGet(ctx, id)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	ref := b.render(ctx, s, cur, importView(s.Lang, job, b.buyProRows(ctx, s)))
	if !importFinished(job) {
		b.watchImport(ctx, s, ref, id)
	}
}

// startImport: пришёл ник. Задача создаётся сразу (импорт идёт в воркере), прогресс обновляется в том же сообщении.
func (b *Bot) startImport(ctx context.Context, s *botmw.Session, m *models.Message, fsm FSM, nick string) {
	b.deleteMsg(ctx, s.ChatID, m.ID)
	cur := msgRef{ID: fsm.MsgID}
	job, err := b.api.ImportStart(ctx, nick)
	if err != nil {
		if ae, ok := apiclient.AsAPIError(err); ok {
			switch ae.Code {
			case "invalid_payload":
				b.render(ctx, s, cur, View{Text: i18n.T(s.Lang, "diary.import_bad_nick"),
					Rows: [][]Button{row(btn(i18n.T(s.Lang, "diary.btn_cancel"), actImport))}})
				return // ожидание ника сохраняется
			case "feature_disabled":
				_ = b.store.ClearFSM(ctx, s.TelegramID)
				b.render(ctx, s, cur, b.limitView(ctx, s, ae, "m"))
				return
			case "conflict":
				_ = b.store.ClearFSM(ctx, s.TelegramID)
				b.showImport(ctx, s, cur)
				return
			}
		}
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	ref := b.render(ctx, s, cur, importView(s.Lang, job, b.buyProRows(ctx, s)))
	b.watchImport(ctx, s, ref, job.Id.String())
}

const (
	defaultPollEvery = 4 * time.Second // не чаще, чем Telegram разрешает править одно сообщение
	maxWatch         = 6 * time.Hour
	maxEditFailures  = 3
)

// watchImport обновляет сообщение с прогрессом, пока импорт не закончится (живой прогресс «120/340»). На одного
// пользователя один наблюдатель: новый заменяет прежний. Рестарт бота наблюдателя обрывает, прогресс восстанавливается
// кнопкой «Обновить» или командой /import.
func (b *Bot) watchImport(ctx context.Context, s *botmw.Session, ref msgRef, jobID string) {
	if ref.ID == 0 {
		return
	}
	base := b.bg
	if base == nil {
		base = context.Background()
	}
	wctx, cancel := context.WithTimeout(apiclient.WithRequestID(apiclient.WithUser(base, s.TelegramID), s.RequestID), maxWatch)
	b.wmu.Lock()
	if b.watchers == nil {
		b.watchers = map[int64]context.CancelFunc{}
	}
	if prev := b.watchers[s.TelegramID]; prev != nil {
		prev()
	}
	b.watchers[s.TelegramID] = cancel
	b.wmu.Unlock()
	sess := *s
	go func() {
		defer cancel()
		every := b.pollEvery
		if every <= 0 {
			every = defaultPollEvery
		}
		failures := 0
		for {
			select {
			case <-wctx.Done():
				return
			case <-time.After(every):
			}
			job, err := b.api.ImportGet(wctx, jobID)
			if err != nil {
				if apiclient.IsCode(err, "not_found") {
					return
				}
				continue // временный сбой API: пробуем в следующий раз
			}
			before := ref
			ref = b.renderQuiet(wctx, &sess, ref, importView(sess.Lang, job, b.buyProRows(wctx, &sess)))
			if ref.ID == 0 || ref == (msgRef{}) {
				failures++
				ref = before
				if failures >= maxEditFailures {
					return // сообщение удалено или недоступно: перестаём
				}
			} else {
				failures = 0
			}
			if importFinished(job) {
				return
			}
		}
	}()
}

// renderQuiet правит сообщение прогресса, но никогда не шлёт новое взамен потерянного: наблюдатель не должен спамить.
func (b *Bot) renderQuiet(ctx context.Context, s *botmw.Session, cur msgRef, v View) msgRef {
	p := &bot.EditMessageTextParams{ChatID: s.ChatID, MessageID: cur.ID, Text: fitText(v.Text, maxText)}
	if len(v.Rows) > 0 {
		p.ReplyMarkup = v.Markup()
	}
	if _, err := b.tg.EditMessageText(ctx, p); err != nil && !isNotModified(err) {
		b.log.Debug("progress edit failed", "err", err)
		return msgRef{}
	}
	return cur
}

// ---------- события и регистрация ----------

// handleEvent получает адресные события API. Пока только логирует тип (содержимое не пишем: оно может быть персональным).
func (b *Bot) handleEvent(_ context.Context, ev redisconsumer.Event) error {
	b.log.Info("event received", "id", ev.ID, "type", ev.Type)
	return nil
}

// registerSelf сообщает хабу Telegram username бота, чтобы другие боты могли строить ссылки на него.
func (b *Bot) registerSelf(ctx context.Context, tg *bot.Bot) {
	for attempt := 1; attempt <= 5; attempt++ {
		callCtx, cancel := context.WithTimeout(ctx, 10*time.Second)
		me, err := tg.GetMe(callCtx)
		if err == nil && me.Username != "" {
			_, err = b.api.RegisterSelf(callCtx, me.Username)
		}
		cancel()
		if err == nil {
			b.log.Info("registered in the hub registry")
			return
		}
		b.log.Warn("cannot register in the hub registry", "attempt", attempt, "err", err)
		select {
		case <-time.After(time.Duration(attempt) * 30 * time.Second):
		case <-ctx.Done():
			return
		}
	}
}

// setCommands регистрирует команды бота (меню «/» в Telegram).
func (b *Bot) setCommands(ctx context.Context, tg *bot.Bot) {
	cmds := []models.BotCommand{
		{Command: "start", Description: "Открыть дневник"},
		{Command: "menu", Description: "Главное меню"},
		{Command: "search", Description: "Найти аниме"},
		{Command: "list", Description: "Мои списки"},
		{Command: "stats", Description: "Статистика"},
		{Command: "import", Description: "Импорт из Shikimori"},
		{Command: "help", Description: "Справка"},
	}
	if _, err := tg.SetMyCommands(ctx, &bot.SetMyCommandsParams{Commands: cmds}); err != nil {
		b.log.Warn("setMyCommands failed", "err", err)
	}
}
