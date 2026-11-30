package main

import (
	"context"
	"crypto/rand"
	"errors"
	"log/slog"
	"strconv"
	"strings"
	"sync"
	"time"
	"unicode/utf8"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// HubAPI — то, что бот использует от клиента хаба. Реализация — *apiclient.Hub; в тестах подставляется заглушка.
// Бот не принимает решений о состоянии дневника: все правила (потолок прогресса, автозавершение, лимит) — в API.
type HubAPI interface {
	botmw.API
	RegisterSelf(ctx context.Context, username string) (*apiclient.BotInfo, error)
	Search(ctx context.Context, q string, limit, offset int64) (*apiclient.SearchPage, error)
	SearchSources(ctx context.Context) (*apiclient.SourceList, error)
	SearchSource(ctx context.Context, source, q string, page, limit int64, group bool) (*apiclient.SourceSearchPage, error)
	SourceFranchise(ctx context.Context, source, externalID string, page, limit int64) (*apiclient.FranchisePage, error)
	SourceTitle(ctx context.Context, source, externalID string) (*apiclient.SourceCard, error)
	DiaryAddFromSource(ctx context.Context, req apiclient.AddFromSource) (*apiclient.CreateResult, error)
	DubSubscriptions(ctx context.Context) (*apiclient.DubSubscriptions, error)
	DubSubscribe(ctx context.Context, titleID int64) (*apiclient.DubSubscribeResult, error)
	DubUnsubscribe(ctx context.Context, titleID int64) error
	NotifyTitle(ctx context.Context, titleID int64) (*apiclient.TitleNotify, error)
	NotifySubscribe(ctx context.Context, titleID int64, withDub *bool) (*apiclient.TitleNotify, error)
	NotifyUnsubscribe(ctx context.Context, titleID int64) error
	NotifySettings(ctx context.Context) (*apiclient.NotifySettings, error)
	NotifySetLead(ctx context.Context, text string) (*apiclient.NotifySettings, error)
	NotifyAck(ctx context.Context, deliveryID int64, action apiclient.AckAction) (*apiclient.AckResult, error)
	Title(ctx context.Context, id int64) (*apiclient.TitleCard, error)
	DiarySummary(ctx context.Context) (*apiclient.Summary, error)
	DiaryList(ctx context.Context, status *apiclient.Status, sort apiclient.Sort, genre, rating int64, cursor string, limit int64) (*apiclient.EntryPage, error)
	DiaryGroups(ctx context.Context, status *apiclient.Status, sort apiclient.Sort, genre, rating int64, cursor string, limit int64) (*apiclient.GroupedPage, error)
	DiaryListView(ctx context.Context) (*apiclient.ListView, error)
	DiarySetListView(ctx context.Context, v apiclient.ListView) (*apiclient.ListView, error)
	DiaryFacets(ctx context.Context, status *apiclient.Status, genre int64) (*apiclient.DiaryFacets, error)
	DiaryFranchise(ctx context.Context, id int64) (*apiclient.FranchiseView, error)
	DiaryAddFranchise(ctx context.Context, id int64, status *apiclient.Status) (*apiclient.AddAllResult, error)
	DiaryAddFranchiseFromSource(ctx context.Context, source, externalID string, status *apiclient.Status) (*apiclient.AddAllResult, error)
	DiaryAdd(ctx context.Context, req apiclient.CreateEntry) (*apiclient.CreateResult, error)
	DiaryEntry(ctx context.Context, titleID int64) (*apiclient.Entry, error)
	EntryNeighbors(ctx context.Context, titleID int64) (*apiclient.EntryNeighbors, error)
	DiaryPatch(ctx context.Context, titleID int64, p apiclient.EntryPatch) (*apiclient.Entry, error)
	DiaryDelete(ctx context.Context, titleID int64) error
	DiaryStats(ctx context.Context, period apiclient.Period) (*apiclient.Stats, error)
	DiarySettings(ctx context.Context) (*apiclient.DiarySettings, error)
	DiarySetSettings(ctx context.Context, req apiclient.PutDiarySettings) (*apiclient.DiarySettings, error)
	ImportStart(ctx context.Context, username string) (*apiclient.ImportJob, error)
	ImportGet(ctx context.Context, id string) (*apiclient.ImportJob, error)
	ImportActive(ctx context.Context) (*apiclient.ImportJob, error)
	Friends(ctx context.Context) (*apiclient.FriendList, error)
	Friend(ctx context.Context, linkID int64) (*apiclient.FriendItem, error)
	FriendRemove(ctx context.Context, linkID int64) error
	FriendBlock(ctx context.Context, linkID int64) error
	FriendPrefs(ctx context.Context, linkID int64, level *apiclient.Level, acceptShares *bool) (*apiclient.FriendItem, error)
	FriendDiary(ctx context.Context, linkID int64, cursor string, limit int64) (*apiclient.FriendDiary, error)
	FriendInviteCreate(ctx context.Context) (*apiclient.InviteCreated, error)
	FriendInvitePreview(ctx context.Context, code string) (*apiclient.InvitePreview, error)
	FriendInviteAccept(ctx context.Context, code string) (*apiclient.AcceptResult, error)
	ShareSend(ctx context.Context, linkID, titleID int64) (*apiclient.SendResult, error)
	SharesIncoming(ctx context.Context) ([]apiclient.IncomingShare, error)
	ShareAccept(ctx context.Context, shareID int64) (*apiclient.ShareAcceptResult, error)
	ShareDecline(ctx context.Context, shareID int64) error
}

// Telegram — методы Bot API, которые использует бот (их реализует *bot.Bot).
type Telegram interface {
	SendMessage(ctx context.Context, p *bot.SendMessageParams) (*models.Message, error)
	SendPhoto(ctx context.Context, p *bot.SendPhotoParams) (*models.Message, error)
	SendRichMessage(ctx context.Context, p *bot.SendRichMessageParams) (*models.Message, error)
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

	// gate помнит отказы Rich Messages (общий на бота); noRich выключает их (RICH_MESSAGES=false): карточка идёт MarkdownV2-таблицей.
	gate   spa.RichGate
	noRich bool

	// dedup и dubs: дедупликация доменных событий по event_id и ограничитель скорости уведомлений.
	dedup Dedup
	dubs  dubSender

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

// msgRef — сообщение, которое правим (id и фото ли оно).
type msgRef = spa.Ref

func refOf(m *models.Message) msgRef { return spa.RefOf(m) }

// screen — «одностраничный» показ: у чата один живой экран, который правится на месте (libs/go/spa).
func (b *Bot) screen() *spa.Screen {
	return &spa.Screen{TG: b.tg, Store: b.store, Log: b.log, Gate: &b.gate, NoRich: b.noRich}
}

// render показывает экран: правит cur (сообщение с нажатой кнопкой или живое сообщение чата), а при смене типа
// (текст ↔ фото) или невозможной правке заменяет его, так что в чате остаётся один экран.
func (b *Bot) render(ctx context.Context, s *botmw.Session, cur msgRef, v View) msgRef {
	return b.screen().Show(ctx, s.ChatID, cur, v)
}

// liveOr — живое сообщение чата; если его нет, сообщение, запомненное в состоянии диалога.
func (b *Bot) liveOr(ctx context.Context, s *botmw.Session, id int) msgRef {
	if live := b.screen().Live(ctx, s.ChatID); live.ID != 0 {
		return live
	}
	return msgRef{ID: id}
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
		b.screen().Forget(ctx, s.ChatID, m.ID) // команда не остаётся в чате: экран правится на месте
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
	case fsmLead:
		b.saveLead(ctx, s, m, fsm, text)
	case fsmEpisode:
		b.saveEpisode(ctx, s, m, fsm, text)
	default:
		// Ждём поиск или ничего не ждём: любой текст — это поиск по названию.
		b.screen().Forget(ctx, s.ChatID, m.ID)
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.runSearch(ctx, s, b.liveOr(ctx, s, fsm.MsgID), text)
	}
}

func (b *Bot) onCommand(ctx context.Context, s *botmw.Session, cmd, args string) {
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	cur := b.screen().Live(ctx, s.ChatID)
	switch cmd {
	case "/start", "/menu":
		if cmd == "/start" && s.Start.Invite != "" {
			b.showInvitePreview(ctx, s, cur, s.Start.Invite) // приглашение в друзья: предпросмотр, принимает человек сам
			return
		}
		b.showMenu(ctx, s, cur)
	case "/search":
		if args != "" {
			b.runSearch(ctx, s, cur, args)
			return
		}
		b.askSearch(ctx, s, cur)
	case "/list":
		b.showList(ctx, s, cur, "w", "r", 1)
	case "/dub":
		b.showDubList(ctx, s, cur)
	case "/stats":
		b.showStats(ctx, s, cur, "a", "o")
	case "/import":
		b.showImport(ctx, s, cur)
	case "/help":
		b.render(ctx, s, cur, helpView(s.Lang))
	default:
		b.showMenu(ctx, s, cur)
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
	case actFriends, actFriendOpen, actFriendDiary, actFriendLevel, actFriendAccept, actFriendDelAsk, actFriendDelYes, actFriendBlkAsk, actFriendBlkYes,
		actInviteNew, actShares, actShareAccept, actShareDecline, actSharePick, actShareSend, actInviteYes:
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		toast, _ := b.routeFriends(ctx, s, cur, cb)
		return toast
	case actList:
		page, ok := cb.Int(2)
		if _, known := statusCodes[cb.Arg(0)]; !known || !ok || (cb.Arg(1) != "r" && cb.Arg(1) != "n") {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.showList(ctx, s, cur, cb.Arg(0), cb.Arg(1), page)
	case actListMem:
		b.showListFromMemory(ctx, s, cur)
	case actListRating:
		n, ok := cb.Int(0)
		if !ok || n < 0 || n > 10 {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		return b.setListRating(ctx, s, cur, int64(n))
	case actStatsDrill:
		return b.drillList(ctx, s, cur, cb.Arg(0), cb.Arg(1))
	case actStatsView:
		if !validStatsPeriod(cb.Arg(0)) || !validStatsSection(cb.Arg(1)) {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		b.showStats(ctx, s, cur, cb.Arg(0), cb.Arg(1))
	case actListGenre:
		g, ok := cb.Int(0)
		if !ok || g < 0 {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		return b.setListGenre(ctx, s, cur, int64(g))
	case actNotifyMenu:
		return b.showNotifyMenu(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actNotifySet:
		if cb.TitleID(0) == 0 || (cb.Arg(1) != "0" && cb.Arg(1) != "1") {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		return b.setNotify(ctx, s, cur, cb.TitleID(0), nil, cb.Arg(1) == "1", cb.Arg(2))
	case actNotifyDub:
		if cb.TitleID(0) == 0 || (cb.Arg(1) != "0" && cb.Arg(1) != "1") {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		on := cb.Arg(1) == "1"
		return b.setNotify(ctx, s, cur, cb.TitleID(0), &on, true, cb.Arg(2))
	case actNotifyLead:
		return b.askLead(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actNotifyOpen:
		delivery, ok := cb.Int(0)
		if !ok || cb.TitleID(1) == 0 {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		return b.notifyOpen(ctx, s, cur, int64(delivery), cb.TitleID(1))
	case actNotifyOff:
		delivery, ok := cb.Int(0)
		if !ok {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		return b.notifyOff(ctx, s, cur, int64(delivery))
	case actFranchiseView:
		return b.showDiaryFranchise(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actSourcePick:
		return b.showSourcePick(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actSourceSet:
		return b.setSourceFromCard(ctx, s, cur, cb.Arg(0), cb.TitleID(1), cb.Arg(2))
	case actFranchiseAdd:
		return b.addFranchiseAll(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actPrefSource:
		return b.setPreferredSource(ctx, s, cur, cb.Arg(0))
	case actSearchAsk:
		b.askSearch(ctx, s, cur)
	case actSearchPg:
		page, _ := cb.Int(1)
		b.showSearchPage(ctx, s, cur, cb.Arg(0), max(page, 1))
	case actSourceSw:
		return b.switchSource(ctx, s, cur, cb.Arg(0), cb.Arg(1))
	case actSearchMode:
		return b.switchMode(ctx, s, cur, cb.Arg(0), cb.Arg(1))
	case actFranchiseCard:
		searchPage, ok := cb.Int(2)
		if !ok {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		return b.showFranchiseCard(ctx, s, cur, cb.Arg(0), cb.Arg(1), searchPage)
	case actFranchiseSrcAdd:
		searchPage, ok := cb.Int(3)
		if !ok || (cb.Arg(2) != "p" && cb.Arg(2) != "w") {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		return b.addFranchiseFromSource(ctx, s, cur, cb.Arg(0), cb.Arg(1), cb.Arg(2), searchPage)
	case actMainOnlyCard:
		searchPage, ok := cb.Int(3)
		if !ok || (cb.Arg(2) != "0" && cb.Arg(2) != "1") {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		if toast := b.setMainOnly(ctx, s, cb.Arg(2) == "1"); toast != "" {
			return toast
		}
		return b.showFranchiseCard(ctx, s, cur, cb.Arg(0), cb.Arg(1), searchPage)
	case actMainOnlyDiary:
		if cb.TitleID(0) == 0 || (cb.Arg(1) != "0" && cb.Arg(1) != "1") {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		if toast := b.setMainOnly(ctx, s, cb.Arg(1) == "1"); toast != "" {
			return toast
		}
		return b.showDiaryFranchise(ctx, s, cur, cb.TitleID(0), cb.Arg(2))
	case actFranchise:
		page, ok1 := cb.Int(2)
		searchPage, ok2 := cb.Int(3)
		if !ok1 || !ok2 {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		return b.showFranchise(ctx, s, cur, cb.Arg(0), cb.Arg(1), page, searchPage)
	case actNop:
		// крайняя стрелка страниц: ничего не делаем
	case actDubSet:
		on := cb.Arg(1) == "1"
		if cb.TitleID(0) == 0 || (cb.Arg(1) != "0" && cb.Arg(1) != "1") {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		return b.setDub(ctx, s, cur, cb.TitleID(0), on, cb.Arg(2))
	case actDubList:
		b.showDubList(ctx, s, cur)
	case actSourceItem:
		return b.showSourceCard(ctx, s, cur, cb.Arg(0), cb.Arg(1), cb.Arg(2))
	case actSourceAdd:
		return b.addFromSource(ctx, s, cur, cb.Arg(0), cb.Arg(1), cb.Arg(2), cb.Arg(3))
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
	case actEpisodeAsk:
		return b.askEpisode(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actResetAsk:
		return b.askReset(ctx, s, cur, cb.TitleID(0), cb.Arg(1))
	case actResetYes:
		return b.setProgress(ctx, s, cur, cb.TitleID(0), 0, cb.Arg(1))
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
		if !validStatsPeriod(cb.Arg(0)) {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		b.showStats(ctx, s, cur, cb.Arg(0), "o")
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
		if (cb.Arg(0) != "p" && cb.Arg(0) != "n" && cb.Arg(0) != "g" && cb.Arg(0) != "m") || (cb.Arg(1) != "0" && cb.Arg(1) != "1") {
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
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.search_short"), row(btn(i18n.T(s.Lang, "diary.btn_search"), actSearchAsk)), toMenu(s.Lang)))
			return
		}
		if _, isAPI := apiclient.AsAPIError(err); isAPI {
			b.render(ctx, s, cur, b.failView(s, err, ""))
			return
		}
		// Ответа от API нет вовсе (таймаут, обрыв): для человека это «источник сейчас недоступен, можно повторить», а не общая ошибка.
		b.log.Warn("source search got no answer", "source", active, "request_id", s.RequestID)
		res = &apiclient.SourceSearchPage{Source: active, Status: apiclient.Unavailable, Retryable: true, Page: int64(page)}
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

// showFranchise показывает состав франшизы: страницу участников в порядке выхода. searchPage — страница поиска, откуда пришли.
func (b *Bot) showFranchise(ctx context.Context, s *botmw.Session, cur msgRef, source, ext string, page, searchPage int) string {
	if !isSourceCode(source) || !isDigits(ext) || page < 1 || searchPage < 1 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	if ref := b.render(ctx, s, cur, franchiseWaitView(s.Lang, searchPage)); ref.ID != 0 {
		cur = ref
	}
	sources, _ := b.sources(ctx)
	res, err := b.api.SourceFranchise(ctx, source, ext, int64(page), perPage)
	if err != nil {
		if _, isAPI := apiclient.AsAPIError(err); isAPI {
			b.render(ctx, s, cur, b.failView(s, err, backSearch(searchPage)))
			return ""
		}
		b.log.Warn("source franchise got no answer", "source", source, "request_id", s.RequestID)
		res = &apiclient.FranchisePage{Source: source, Status: apiclient.Unavailable, Retryable: true, Page: int64(page)}
	}
	// Франшизы нет (источник знает тайтл, но состава не дал) или в ней один тайтл: пустой «состав» не нужен, открываем сам тайтл.
	if res.Status == apiclient.Empty || (res.Status == apiclient.Ok && page == 1 && !res.HasMore && len(res.Items) == 1 && res.SideTotal == 0) {
		back := backSearch(searchPage)
		if res.Status == apiclient.Ok {
			h := res.Items[0]
			if h.TitleId != nil {
				return b.showCard(ctx, s, cur, *h.TitleId, back, cardOpts{})
			}
			return b.showSourceCard(ctx, s, cur, h.Source, h.ExternalId, back)
		}
		return b.showSourceCard(ctx, s, cur, source, ext, back)
	}
	b.render(ctx, s, cur, franchiseView(franchiseScreen{
		Lang: s.Lang, Source: source, SourceName: sourceName(sources, source), ExternalID: ext, Page: page, SearchPage: searchPage, Result: res,
	}))
	return ""
}

// fetchFranchise читает страницу состава; сбой источника без ответа API превращается в «недоступен» с возможностью повтора.
// ok=false — экран ошибки уже показан.
func (b *Bot) fetchFranchise(ctx context.Context, s *botmw.Session, cur msgRef, source, ext string, page, searchPage int) (*apiclient.FranchisePage, bool) {
	res, err := b.api.SourceFranchise(ctx, source, ext, int64(page), perPage)
	if err != nil {
		if _, isAPI := apiclient.AsAPIError(err); isAPI {
			b.render(ctx, s, cur, b.failView(s, err, backSearch(searchPage)))
			return nil, false
		}
		b.log.Warn("source franchise got no answer", "source", source, "request_id", s.RequestID)
		res = &apiclient.FranchisePage{Source: source, Status: apiclient.Unavailable, Retryable: true, Page: int64(page)}
	}
	return res, true
}

// showFranchiseCard — карточка франшизы из поиска: сводка по составу, кнопки «добавить всё», «Состав» и переключатель «только основная история».
// Нет франшизы (источник знает тайтл, но состава не дал) или в ней один тайтл без скрытых побочных историй — карточка не нужна, открываем сам тайтл.
func (b *Bot) showFranchiseCard(ctx context.Context, s *botmw.Session, cur msgRef, source, ext string, searchPage int) string {
	if !isSourceCode(source) || !isDigits(ext) || searchPage < 1 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	if ref := b.render(ctx, s, cur, franchiseWaitView(s.Lang, searchPage)); ref.ID != 0 {
		cur = ref
	}
	sources, _ := b.sources(ctx)
	res, ok := b.fetchFranchise(ctx, s, cur, source, ext, 1, searchPage)
	if !ok {
		return ""
	}
	if res.Status == apiclient.Empty || (res.Status == apiclient.Ok && !res.HasMore && len(res.Items) == 1 && res.SideTotal == 0) {
		back := backSearch(searchPage)
		if res.Status == apiclient.Ok {
			h := res.Items[0]
			if h.TitleId != nil {
				return b.showCard(ctx, s, cur, *h.TitleId, back, cardOpts{})
			}
			return b.showSourceCard(ctx, s, cur, h.Source, h.ExternalId, back)
		}
		return b.showSourceCard(ctx, s, cur, source, ext, back)
	}
	b.render(ctx, s, cur, franchiseCardView(franchiseScreen{
		Lang: s.Lang, Source: source, SourceName: sourceName(sources, source), ExternalID: ext, Page: 1, SearchPage: searchPage, Result: res,
	}))
	return ""
}

// addFranchiseFromSource добавляет весь состав франшизы из её карточки в поиске (с учётом «только основная история») и показывает карточку заново.
func (b *Bot) addFranchiseFromSource(ctx context.Context, s *botmw.Session, cur msgRef, source, ext, st string, searchPage int) string {
	if !isSourceCode(source) || !isDigits(ext) || searchPage < 1 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	status := apiclient.Status(statusCodes[st])
	res, err := b.api.DiaryAddFranchiseFromSource(ctx, source, ext, &status)
	if err != nil {
		switch {
		case apiclient.IsCode(err, "not_found"), apiclient.IsCode(err, "conflict"):
			return i18n.T(s.Lang, "diary.add_all_unknown")
		case apiclient.IsCode(err, "rate_limited"), apiclient.IsCode(err, "source_unavailable"):
			return i18n.T(s.Lang, "diary.source_busy")
		}
		if _, isAPI := apiclient.AsAPIError(err); !isAPI {
			return i18n.T(s.Lang, "diary.source_busy")
		}
		b.render(ctx, s, cur, b.failView(s, err, backSearch(searchPage)))
		return ""
	}
	if toast := b.showFranchiseCard(ctx, s, cur, source, ext, searchPage); toast != "" {
		return toast
	}
	return addAllSummary(s.Lang, res)
}

// setMainOnly сохраняет настройку «во франшизах только основная история» (целевое значение); остальные настройки не меняются.
// Возвращает подсказку, если сохранить не вышло (экран остаётся прежним).
func (b *Bot) setMainOnly(ctx context.Context, s *botmw.Session, on bool) string {
	st, err := b.api.DiarySettings(ctx)
	if err != nil {
		return i18n.T(s.Lang, "diary.source_busy")
	}
	if _, err := b.api.DiarySetSettings(ctx, apiclient.PutDiarySettings{ListPublic: st.ListPublic, NotifyNewEpisodes: st.NotifyNewEpisodes, MainStoryOnly: &on}); err != nil {
		return i18n.T(s.Lang, "diary.source_busy")
	}
	return ""
}

// showLocalSearchPage — поиск по локальному каталогу: запасной путь, когда допущенных источников нет.
func (b *Bot) showLocalSearchPage(ctx context.Context, s *botmw.Session, cur msgRef, q string, page int) {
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
	apiSort := apiclient.Recent
	if sortCode == "n" {
		sort, apiSort = apiclient.Name, apiclient.Name
	}
	// Вид списка помнит API: вкладка, сортировка и жанр. Жанр берём оттуда; сменились вкладка или сортировка — запоминаем их.
	var genre, rating int64
	saved, err := b.api.DiaryListView(ctx)
	if err == nil && saved != nil {
		if saved.GenreId != nil {
			genre = *saved.GenreId
		}
		if saved.Rating != nil {
			rating = int64(*saved.Rating)
		}
		if !sameStatus(saved.Status, status) || saved.Sort != apiSort {
			_, _ = b.api.DiarySetListView(ctx, apiclient.ListView{Status: status, Sort: apiSort, GenreId: saved.GenreId, Rating: saved.Rating})
		}
	}
	// Группировка по франшизам включена настройкой (по умолчанию да). Курсоры списков разные, поэтому у режимов свой ключ.
	grouped := false
	if cfg, err := b.api.DiarySettings(ctx); err == nil && cfg != nil {
		grouped = cfg.GroupFranchises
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
	facets, _ := b.api.DiaryFacets(ctx, status, genre) // жанры для фильтров; без них список всё равно показываем
	ex := listExtra{Genre: genre, Rating: rating, Facets: facets}
	if grouped {
		res, err := b.api.DiaryGroups(ctx, status, sort, genre, rating, cursor, listPerPage)
		if err != nil {
			b.render(ctx, s, cur, b.failView(s, err, ""))
			return
		}
		if res.NextCursor != nil {
			_ = b.store.SetCursor(ctx, s.TelegramID, viewKey, page+1, *res.NextCursor)
		}
		sum, _ := b.api.DiarySummary(ctx)
		b.render(ctx, s, cur, groupedListView(s.Lang, st, sortCode, page, res, sum, ex))
		return
	}
	res, err := b.api.DiaryList(ctx, status, sort, genre, rating, cursor, listPerPage)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	if res.NextCursor != nil {
		_ = b.store.SetCursor(ctx, s.TelegramID, viewKey, page+1, *res.NextCursor)
	}
	sum, _ := b.api.DiarySummary(ctx) // счётчики; без них список всё равно показываем
	b.render(ctx, s, cur, listView(s.Lang, st, sortCode, page, res, sum, ex))
}

func sameStatus(a, b *apiclient.Status) bool {
	if a == nil || b == nil {
		return a == nil && b == nil
	}
	return *a == *b
}

// showListFromMemory — «Дневник» с главной: список в том виде, в каком пользователь его оставил (вкладка, сортировка, жанр).
func (b *Bot) showListFromMemory(ctx context.Context, s *botmw.Session, cur msgRef) {
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	code, sortCode := "a", "r"
	if v, err := b.api.DiaryListView(ctx); err == nil && v != nil {
		if v.Status != nil {
			code = statusCode(string(*v.Status))
		}
		if v.Sort == apiclient.Name {
			sortCode = "n"
		}
	}
	b.showList(ctx, s, cur, code, sortCode, 1)
}

// applyListView запоминает вид списка и показывает его первую страницу в этой вкладке и сортировке.
func (b *Bot) applyListView(ctx context.Context, s *botmw.Session, cur msgRef, v apiclient.ListView) string {
	if _, err := b.api.DiarySetListView(ctx, v); err != nil {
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
	b.showList(ctx, s, cur, code, sortCode, 1)
	return ""
}

// setListGenre запоминает жанр (0 — все жанры); остальное в виде списка не меняется.
func (b *Bot) setListGenre(ctx context.Context, s *botmw.Session, cur msgRef, genre int64) string {
	v, err := b.api.DiaryListView(ctx)
	if err != nil || v == nil {
		return i18n.T(s.Lang, "diary.source_busy")
	}
	next := apiclient.ListView{Status: v.Status, Sort: v.Sort, Rating: v.Rating}
	if genre > 0 {
		next.GenreId = &genre
	}
	return b.applyListView(ctx, s, cur, next)
}

// setListRating запоминает фильтр по своей оценке (0 — любые); остальное в виде списка не меняется.
func (b *Bot) setListRating(ctx context.Context, s *botmw.Session, cur msgRef, rating int64) string {
	v, err := b.api.DiaryListView(ctx)
	if err != nil || v == nil {
		return i18n.T(s.Lang, "diary.source_busy")
	}
	next := apiclient.ListView{Status: v.Status, Sort: v.Sort, GenreId: v.GenreId}
	if rating > 0 {
		r := int32(rating)
		next.Rating = &r
	}
	return b.applyListView(ctx, s, cur, next)
}

// drillList — переход из статистики в список: чистый вид (все статусы, по недавним) с одним фильтром: жанр (`g`), оценка (`r`) или статус (`s`).
func (b *Bot) drillList(ctx context.Context, s *botmw.Session, cur msgRef, kind, value string) string {
	v := apiclient.ListView{Sort: apiclient.Recent}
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
	return b.applyListView(ctx, s, cur, v)
}

// showDiaryFranchise — экран франшизы дневника: все записи пользователя в ней. back — токен списка, откуда пришли (`l.<статус>.<сорт>.<стр>`).
func (b *Bot) showDiaryFranchise(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id <= 0 || !validOrigin(back) {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	f, err := b.api.DiaryFranchise(ctx, id)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	mainOnly := false // от настройки зависит, что добавит «весь состав»; не ответила — показываем «выкл»
	if cfg, err := b.api.DiarySettings(ctx); err == nil && cfg != nil {
		mainOnly = cfg.MainStoryOnly
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.render(ctx, s, cur, franchiseDiaryView(s.Lang, f, back, backFranchiseView(id, back), mainOnly))
	return ""
}

// addFranchiseAll добавляет в дневник весь состав франшизы и показывает экран франшизы заново; итог — во всплывающей подсказке.
func (b *Bot) addFranchiseAll(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id <= 0 || !validOrigin(back) {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	res, err := b.api.DiaryAddFranchise(ctx, id, nil)
	if err != nil {
		switch {
		case apiclient.IsCode(err, "not_found"), apiclient.IsCode(err, "conflict"):
			return i18n.T(s.Lang, "diary.add_all_unknown")
		case apiclient.IsCode(err, "rate_limited"), apiclient.IsCode(err, "source_unavailable"):
			return i18n.T(s.Lang, "diary.source_busy")
		}
		if _, isAPI := apiclient.AsAPIError(err); !isAPI {
			return i18n.T(s.Lang, "diary.source_busy") // ответа нет вовсе: можно повторить
		}
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	toast := b.showDiaryFranchise(ctx, s, cur, id, back)
	if toast != "" {
		return toast
	}
	return addAllSummary(s.Lang, res)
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
	b.renderCard(ctx, s, cur, card, back, o)
	return ""
}

func (b *Bot) renderCard(ctx context.Context, s *botmw.Session, cur msgRef, card *apiclient.TitleCard, back string, o cardOpts) {
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	_ = b.store.SetDub(ctx, s.TelegramID, card.Title.Id, card.DubSubscriptionAvailable, card.DubSubscribed)
	c := cardFromTitle(card)
	b.fillNeighbors(ctx, &c)
	b.render(ctx, s, cur, cardView(s.Lang, c, back, o))
}

// fillNeighbors спрашивает у API соседей записи по франшизе для кнопок «Пред / След». Только для записи дневника, у тайтла которой есть франшиза;
// без ответа кнопок просто нет.
func (b *Bot) fillNeighbors(ctx context.Context, c *cardData) {
	if !c.InDiary || c.FranchiseID == nil || c.ID <= 0 {
		return
	}
	if n, err := b.api.EntryNeighbors(ctx, c.ID); err == nil {
		c.Neighbors = n
	}
}

// showSourcePick — выбор источника данных из карточки: тот же личный приоритет, что в настройках (действует для всех тайтлов). Нужно два источника и больше.
func (b *Bot) showSourcePick(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	sources, _ := b.sources(ctx)
	if len(sources) < 2 {
		return i18n.T(s.Lang, "diary.pick_single")
	}
	st, err := b.api.DiarySettings(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	b.render(ctx, s, cur, sourcePickView(s.Lang, sources, st.PreferredSource, id, back))
	return ""
}

// setSourceFromCard выбирает источник данных и возвращает на карточку; если у этого тайтла нет данных выбранного источника — подсказка, что показаны общие.
func (b *Bot) setSourceFromCard(ctx context.Context, s *botmw.Session, cur msgRef, code string, id int64, back string) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	st, err := b.api.DiarySettings(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	value := ""
	if code != "-" {
		sources, _ := b.sources(ctx)
		if !hasSource(sources, code) {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		value = code
	}
	if _, err := b.api.DiarySetSettings(ctx, apiclient.PutDiarySettings{ListPublic: st.ListPublic, NotifyNewEpisodes: st.NotifyNewEpisodes, PreferredSource: &value}); err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	card, err := b.api.Title(ctx, id)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	b.renderCard(ctx, s, cur, card, back, cardOpts{})
	if code != "-" {
		for _, src := range card.Title.Sources {
			if src.Code == code {
				return ""
			}
		}
		sources, _ := b.sources(ctx)
		return i18n.T(s.Lang, "diary.pref_no_data", "source", sourceName(sources, code))
	}
	return ""
}

// entryView рисует карточку из ответа дневника; completed_now → поздравление и сетка оценки.
func (b *Bot) entryView(ctx context.Context, s *botmw.Session, e *apiclient.Entry, back string) View {
	c := cardFromEntry(e)
	b.fillNeighbors(ctx, &c)
	// В ответе дневника флагов озвучки нет: берём то, что API сообщил при показе карточки этого тайтла.
	if avail, sub, ok, _ := b.store.Dub(context.Background(), s.TelegramID, e.Title.Id); ok {
		c.DubAvailable, c.DubSubscribed = avail, sub
	}
	return cardView(s.Lang, c, back, cardOpts{JustCompleted: e.CompletedNow})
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
	b.render(ctx, s, cur, b.entryView(ctx, s, &res.Entry, back))
	return i18n.T(s.Lang, "diary.added_toast")
}

// showSourceCard — карточка результата поиска, которого нет в каталоге (данные из источника, в БД ничего не пишется).
func (b *Bot) showSourceCard(ctx context.Context, s *botmw.Session, cur msgRef, source, externalID, back string) string {
	if source == "" || externalID == "" {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	card, err := b.api.SourceTitle(ctx, source, externalID)
	if err != nil || card == nil {
		if err == nil {
			err = errors.New("empty source card")
		}
		b.sourceFailed(ctx, s, cur, err, back)
		return ""
	}
	// Тайтл уже в каталоге (например, добавлен из другого источника): обычная карточка со всеми действиями.
	if card.TitleId != nil {
		return b.showCard(ctx, s, cur, *card.TitleId, back, cardOpts{})
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.render(ctx, s, cur, sourceCardView(s.Lang, card, back))
	return ""
}

// addFromSource добавляет результат поиска в дневник и показывает обычную карточку уже добавленного тайтла.
func (b *Bot) addFromSource(ctx context.Context, s *botmw.Session, cur msgRef, source, externalID, st, back string) string {
	status := statusCodes[st]
	if source == "" || externalID == "" || (st != "p" && st != "w") {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	status2 := apiclient.Status(status)
	res, err := b.api.DiaryAddFromSource(ctx, apiclient.AddFromSource{Source: source, ExternalId: externalID, Status: &status2})
	if err != nil {
		return b.sourceAddFailed(ctx, s, cur, err, back)
	}
	b.render(ctx, s, cur, b.entryView(ctx, s, &res.Entry, back))
	return i18n.T(s.Lang, "diary.added_toast")
}

// sourceFailed — ошибка чтения карточки источника: лимит запросов и недоступность источника говорят по-своему, остальное — общий экран ошибки.
func (b *Bot) sourceFailed(ctx context.Context, s *botmw.Session, cur msgRef, err error, back string) {
	if ae, ok := apiclient.AsAPIError(err); ok {
		switch ae.Code {
		case "not_found":
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.source_title_gone"), row(backButton(s.Lang, back)), toMenu(s.Lang)))
			return
		case "rate_limited", "source_unavailable":
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.source_busy"), row(backButton(s.Lang, back)), toMenu(s.Lang)))
			return
		}
	}
	b.render(ctx, s, cur, b.failView(s, err, back))
}

// sourceAddFailed — ошибка добавления из источника; возвращает подсказку-тост, если экран менять не нужно.
func (b *Bot) sourceAddFailed(ctx context.Context, s *botmw.Session, cur msgRef, err error, back string) string {
	if ae, ok := apiclient.AsAPIError(err); ok {
		switch ae.Code {
		case "conflict":
			return i18n.T(s.Lang, "diary.source_cannot_add")
		case "rate_limited", "source_unavailable":
			return i18n.T(s.Lang, "diary.source_busy")
		}
	}
	return b.entryFailed(ctx, s, cur, err, back)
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
	b.render(ctx, s, cur, b.entryView(ctx, s, e, back))
	return toast
}

func (b *Bot) setProgress(ctx context.Context, s *botmw.Session, cur msgRef, id int64, target int32, back string) string {
	return b.patchAndShow(ctx, s, cur, id, apiclient.EntryPatch{Progress: &target}, back, "")
}

// askReset просит подтвердить «с нуля»: прогресс обнуляется, дата окончания пропадает (оценка и заметка остаются).
func (b *Bot) askReset(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		return b.entryFailed(ctx, s, cur, err, back)
	}
	b.render(ctx, s, cur, confirmView(s.Lang, "diary.confirm_reset", cardFromEntry(e), "diary.btn_yes_from_start", actResetYes, back))
	return ""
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

// askEpisode просит ввести номер серии текстом: быстрее, чем нажимать «+1» много раз.
func (b *Bot) askEpisode(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		return b.entryFailed(ctx, s, cur, err, back)
	}
	ref := b.render(ctx, s, cur, episodePromptView(s.Lang, cardFromEntry(e), back, ""))
	_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmEpisode, MsgID: ref.ID, TitleID: id, Back: back})
	return ""
}

// saveEpisode: пришёл номер серии. Целевое значение уходит в API; допустимость (серия ещё не вышла, больше числа серий) решает он:
// отказ — подсказка, ожидание сохраняется.
func (b *Bot) saveEpisode(ctx context.Context, s *botmw.Session, m *models.Message, fsm FSM, text string) {
	b.screen().Forget(ctx, s.ChatID, m.ID)
	cur := b.liveOr(ctx, s, fsm.MsgID)
	n, err := strconv.Atoi(strings.TrimSpace(text))
	if err != nil || n < 0 || n > 100000 {
		e, derr := b.api.DiaryEntry(ctx, fsm.TitleID)
		if derr != nil {
			_ = b.store.ClearFSM(ctx, s.TelegramID)
			b.entryFailed(ctx, s, cur, derr, fsm.Back)
			return
		}
		b.render(ctx, s, cur, episodePromptView(s.Lang, cardFromEntry(e), fsm.Back, i18n.T(s.Lang, "diary.episode_nan")))
		return
	}
	target := int32(n)
	e, err := b.api.DiaryPatch(ctx, fsm.TitleID, apiclient.EntryPatch{Progress: &target})
	if err != nil {
		if apiclient.IsCode(err, "invalid_payload") {
			cur2, derr := b.api.DiaryEntry(ctx, fsm.TitleID)
			if derr == nil {
				b.render(ctx, s, cur, episodePromptView(s.Lang, cardFromEntry(cur2), fsm.Back, i18n.T(s.Lang, "diary.err_no_episode")))
				return
			}
		}
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.entryFailed(ctx, s, cur, err, fsm.Back)
		return
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.render(ctx, s, cur, b.entryView(ctx, s, e, fsm.Back))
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
			b.screen().Forget(ctx, s.ChatID, m.ID)
			b.render(ctx, s, b.liveOr(ctx, s, fsm.MsgID), simpleView(i18n.T(s.Lang, "diary.note_too_long"),
				row(btn(i18n.T(s.Lang, "diary.btn_cancel"), actTitle, strconv.FormatInt(fsm.TitleID, 10), fsm.Back))))
			return
		}
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.entryFailed(ctx, s, b.liveOr(ctx, s, fsm.MsgID), err, fsm.Back)
		return
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.screen().Forget(ctx, s.ChatID, m.ID)
	b.render(ctx, s, b.liveOr(ctx, s, fsm.MsgID), b.entryView(ctx, s, e, fsm.Back))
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

func validStatsPeriod(p string) bool  { return p == "a" || p == "y" || p == "m" }
func validStatsSection(s string) bool { return s == "o" || s == "r" || s == "g" || s == "d" }

func (b *Bot) showStats(ctx context.Context, s *botmw.Session, cur msgRef, period, section string) {
	p := apiclient.All
	switch period {
	case "y":
		p = apiclient.Year
	case "m":
		p = apiclient.Month
	}
	st, err := b.api.DiaryStats(ctx, p)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, statsView(s.Lang, st, section))
}

func (b *Bot) showSettings(ctx context.Context, s *botmw.Session, cur msgRef) {
	st, err := b.api.DiarySettings(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.renderSettings(ctx, s, cur, st)
}

func (b *Bot) renderSettings(ctx context.Context, s *botmw.Session, cur msgRef, st *apiclient.DiarySettings) {
	sources, _ := b.sources(ctx)
	b.render(ctx, s, cur, settingsView(s.Lang, st, b.mw.HubLink(ctx, botmw.StartParams{From: "diary"}), sources))
}

// setFlag выставляет один флаг в абсолютное значение; второй сохраняется как есть.
func (b *Bot) setFlag(ctx context.Context, s *botmw.Session, cur msgRef, which string, on bool) {
	st, err := b.api.DiarySettings(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	req := apiclient.PutDiarySettings{ListPublic: st.ListPublic, NotifyNewEpisodes: st.NotifyNewEpisodes}
	switch which {
	case "p":
		req.ListPublic = on
	case "g":
		req.GroupFranchises = &on
	case "m":
		req.MainStoryOnly = &on
	default:
		req.NotifyNewEpisodes = on
	}
	st, err = b.api.DiarySetSettings(ctx, req)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.renderSettings(ctx, s, cur, st)
}

// setPreferredSource выбирает источник, чьи названия, постер и описание пользователь предпочитает; `-` возвращает общий приоритет каталога.
func (b *Bot) setPreferredSource(ctx context.Context, s *botmw.Session, cur msgRef, code string) string {
	st, err := b.api.DiarySettings(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return ""
	}
	value := ""
	if code != "-" {
		sources, _ := b.sources(ctx)
		if !hasSource(sources, code) {
			return i18n.T(s.Lang, "diary.stale_button")
		}
		value = code
	}
	st, err = b.api.DiarySetSettings(ctx, apiclient.PutDiarySettings{ListPublic: st.ListPublic, NotifyNewEpisodes: st.NotifyNewEpisodes, PreferredSource: &value})
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return ""
	}
	b.renderSettings(ctx, s, cur, st)
	return ""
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
	b.screen().Forget(ctx, s.ChatID, m.ID)
	cur := b.liveOr(ctx, s, fsm.MsgID)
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
	return b.screen().Update(ctx, s.ChatID, cur, v)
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
			botUsername.Store(&me.Username)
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
