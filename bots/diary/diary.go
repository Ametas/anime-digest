package main

import (
	"context"
	"io"
	"log/slog"
	"sync"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/emoji"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// HubAPI — то, что бот использует от клиента хаба. Реализация — *apiclient.Hub; в тестах подставляется заглушка.
// Бот не принимает решений о состоянии дневника: все правила (потолок прогресса, автозавершение, лимит) — в API.
type HubAPI interface {
	botmw.API
	SearchSources(ctx context.Context) (*apiclient.SourceList, error)
	SearchSource(ctx context.Context, media apiclient.MediaType, source, q string, page, limit int64, group bool) (*apiclient.SourceSearchPage, error)
	SourceFranchise(ctx context.Context, source, externalID string, page, limit int64) (*apiclient.FranchisePage, error)
	SourceTitle(ctx context.Context, media apiclient.MediaType, source, externalID string) (*apiclient.SourceCard, error)
	DiaryAddFromSource(ctx context.Context, req apiclient.AddFromSource) (*apiclient.CreateResult, error)
	DubSubscriptions(ctx context.Context) (*apiclient.DubSubscriptions, error)
	DubSubscribe(ctx context.Context, titleID int64) (*apiclient.DubSubscribeResult, error)
	DubUnsubscribe(ctx context.Context, titleID int64) error
	NotifyTitle(ctx context.Context, titleID int64) (*apiclient.TitleNotify, error)
	NotifySubscriptions(ctx context.Context) (*apiclient.Subscriptions, error)
	NotifySubscribe(ctx context.Context, titleID int64, withDub *bool) (*apiclient.TitleNotify, error)
	NotifyUnsubscribe(ctx context.Context, titleID int64) error
	NotifySettings(ctx context.Context) (*apiclient.NotifySettings, error)
	NotifySetLead(ctx context.Context, text string) (*apiclient.NotifySettings, error)
	NotifyAck(ctx context.Context, deliveryID int64, action apiclient.AckAction) (*apiclient.AckResult, error)
	Title(ctx context.Context, id int64) (*apiclient.TitleCard, error)
	TitleSetSource(ctx context.Context, titleID int64, source string) (*apiclient.TitleSourceResult, error)
	FranchiseSetSource(ctx context.Context, franchiseID int64, source string) (*apiclient.FranchiseSourceResult, error)
	DiarySummary(ctx context.Context, media apiclient.MediaType) (*apiclient.Summary, error)
	DiaryList(ctx context.Context, media apiclient.MediaType, status *apiclient.Status, sort apiclient.Sort, genre, rating int64, cursor string, limit int64) (*apiclient.EntryPage, error)
	DiaryGroups(ctx context.Context, status *apiclient.Status, sort apiclient.Sort, genre, rating int64, cursor string, limit int64) (*apiclient.GroupedPage, error)
	DiaryListView(ctx context.Context) (*apiclient.ListView, error)
	DiarySetListView(ctx context.Context, v apiclient.ListView) (*apiclient.ListView, error)
	DiaryFacets(ctx context.Context, media apiclient.MediaType, status *apiclient.Status, genre int64) (*apiclient.DiaryFacets, error)
	DiaryFranchise(ctx context.Context, id int64) (*apiclient.FranchiseView, error)
	DiaryAddFranchise(ctx context.Context, id int64, status *apiclient.Status) (*apiclient.AddAllResult, error)
	DiaryAddFranchiseFromSource(ctx context.Context, source, externalID string, status *apiclient.Status) (*apiclient.AddAllResult, error)
	DiaryAdd(ctx context.Context, req apiclient.CreateEntry) (*apiclient.CreateResult, error)
	DiaryEntry(ctx context.Context, titleID int64) (*apiclient.Entry, error)
	EntryNeighbors(ctx context.Context, titleID int64) (*apiclient.EntryNeighbors, error)
	WatchLinkGet(ctx context.Context, titleID int64) (*apiclient.WatchLink, error)
	WatchLinkPut(ctx context.Context, titleID int64, url string) (*apiclient.WatchLink, error)
	WatchLinkDelete(ctx context.Context, titleID int64) error
	DiaryPatch(ctx context.Context, titleID int64, p apiclient.EntryPatch) (*apiclient.Entry, error)
	AnswerMangaInvite(ctx context.Context, animeID int64, answer apiclient.InviteAnswer) (*apiclient.InviteAnswered, error)
	MarkKnownRead(ctx context.Context, titleID int64) (*apiclient.Entry, error)
	DiaryDelete(ctx context.Context, titleID int64) error
	DiaryStats(ctx context.Context, media apiclient.MediaType, period apiclient.Period) (*apiclient.Stats, error)
	DiarySettings(ctx context.Context) (*apiclient.DiarySettings, error)
	DiarySetSettings(ctx context.Context, req apiclient.PutDiarySettings) (*apiclient.DiarySettings, error)
	ImportStart(ctx context.Context, media apiclient.MediaType, source, username string) (*apiclient.ImportJob, error)
	ImportStartFile(ctx context.Context, name string, body io.Reader) (*apiclient.ImportJob, error)
	ImportGet(ctx context.Context, id string) (*apiclient.ImportJob, error)
	ImportActive(ctx context.Context) (*apiclient.ImportJob, error)
	Friends(ctx context.Context) (*apiclient.FriendList, error)
	Friend(ctx context.Context, linkID int64) (*apiclient.FriendItem, error)
	FriendRemove(ctx context.Context, linkID int64) error
	FriendBlock(ctx context.Context, linkID int64) error
	FriendPrefs(ctx context.Context, linkID int64, level *apiclient.PrefLevel, acceptShares *bool) (*apiclient.FriendItem, error)
	FriendSettings(ctx context.Context) (*apiclient.FriendSettings, error)
	FriendSettingsPut(ctx context.Context, alias *string, acceptShares bool, level *apiclient.Level) (*apiclient.FriendSettings, error)
	FriendsUnnamed(ctx context.Context) ([]int64, error)
	FriendsNamesPut(ctx context.Context, names []apiclient.TelegramName) (int64, error)
	FriendDiary(ctx context.Context, linkID int64, media apiclient.MediaType, status *apiclient.Status, cursor string, limit int64) (*apiclient.FriendDiary, error)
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
	GetChat(ctx context.Context, p *bot.GetChatParams) (*models.ChatFullInfo, error)
}

type Bot struct {
	api   HubAPI
	tg    Telegram
	store Store
	mw    *botmw.Middleware
	log   *slog.Logger

	// emoji — премиум-эмодзи (nil — обычные символы); шорткоды `:имя:` в текстах превращает слой экранов.
	emoji *emoji.Library

	// gate помнит отказы Rich Messages (общий на бота); noRich выключает их (RICH_MESSAGES=false): карточка идёт MarkdownV2-таблицей.
	gate   spa.RichGate
	noRich bool

	// dedup и dubs: дедупликация доменных событий по event_id и ограничитель скорости уведомлений.
	dedup Dedup
	dubs  dubSender

	// nameTries — кого недавно спрашивали о имени у Telegram (friend_names.go).
	nameTries nameTries

	// files скачивает документы, присланные боту (файл списка для импорта); nil — приём файлов выключен.
	files FileFetcher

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

// msgRef — сообщение, которое правим (id и фото ли оно).
type msgRef = spa.Ref

func refOf(m *models.Message) msgRef { return spa.RefOf(m) }

// screen — «одностраничный» показ: у чата один живой экран, который правится на месте (libs/go/spa).
func (b *Bot) screen() *spa.Screen {
	return &spa.Screen{TG: b.tg, Store: b.store, Log: b.log, Gate: &b.gate, NoRich: b.noRich, Emoji: b.emoji}
}

// render показывает экран: правит cur (сообщение с нажатой кнопкой или живое сообщение чата), а при смене типа
// (текст ↔ фото) или невозможной правке заменяет его, так что в чате остаётся один экран.
// Внизу экрана добавляется ряд «← Назад · :home: Меню» ([withNav]); экраны сами этих кнопок не рисуют.
func (b *Bot) render(ctx context.Context, s *botmw.Session, cur msgRef, v View) msgRef {
	return b.screen().Show(ctx, s.ChatID, cur, withNav(s.Lang, v, b.navPrev(ctx, s)))
}

// renderBare показывает экран без ряда навигации: главное меню, от которого возвращаться некуда.
func (b *Bot) renderBare(ctx context.Context, s *botmw.Session, cur msgRef, v View) msgRef {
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
	return simpleView(i18n.T(s.Lang, key))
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

	return simpleView(text, rows...)
}
