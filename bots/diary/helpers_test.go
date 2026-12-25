package main

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"log/slog"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"
	openapi_types "github.com/oapi-codegen/runtime/types"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
)

const testUser = int64(4242)

func p[T any](v T) *T { return &v }

// problem — ошибка API в том виде, в каком её отдаёт клиент.
func problem(code string, status int, extra map[string]any) error {
	return &apiclient.APIError{Status: status, Code: code, Detail: "technical detail request_id=zzz", Extra: extra}
}

var errNet = errors.New("dial tcp 10.0.0.1:8080: connection refused")

// fakeAPI — заглушка клиента хаба: настраиваемые ответы и запись вызовов.
type fakeAPI struct {
	invited *apiclient.InviteAnswered // ответ на приглашение в мангу
	mu      sync.Mutex
	calls   []string
	// states — что бот сообщил хабу о состоянии пользователей (`BotState`).
	states []apiclient.BotStateRequest

	summary apiclient.Summary
	// манга: счётчики раздела и какие разделы спрашивал бот («метод:раздел»)
	mangaSummary apiclient.Summary
	mangaCalls   []string
	summaryErr   error
	search       *apiclient.SearchPage
	searchErr    error
	searchQs     []string
	onSearch     func() // вызывается в начале Search: проверить, что уже показано
	// поиск по источникам: список источников, ответы по коду источника, вызовы
	sources     *apiclient.SourceList
	sourcesErr  error
	sourceRes   map[string]*apiclient.SourceSearchPage
	sourceErr   error
	sourceCalls []sourceCall
	sourceGroup []bool // флаг «по франшизам» каждого вызова SearchSource
	onSource    func() // вызывается внутри SearchSource (имитация медленного ответа)
	// состав франшизы: ответы по ключу "источник:id", вызовы и ошибка
	franchiseRes   map[string]*apiclient.FranchisePage
	franchiseErr   error
	franchiseCalls []sourceCall
	// карточка источника и добавление из источника
	srcCard     *apiclient.SourceCard
	srcCardErr  error
	srcCardReqs [][2]string
	srcAddRes   *apiclient.CreateResult
	srcAddErr   error
	srcAddReqs  []apiclient.AddFromSource
	// подписка на озвучку
	dubList    *apiclient.DubSubscriptions
	dubListErr error
	dubSubErr  error
	dubSubs    []int64
	dubUnsubs  []int64
	card       *apiclient.TitleCard
	cardErr    error
	list       *apiclient.EntryPage
	listErr    error
	listCalls  []listCall
	entry      *apiclient.Entry
	entryErr   error

	addRes   *apiclient.CreateResult
	addErr   error
	addReqs  []apiclient.CreateEntry
	patchRes *apiclient.Entry
	patchErr error
	patches  []patchCall
	delErr   error
	deleted  []int64
	bots     []apiclient.BotInfo

	stats       *apiclient.Stats
	statsErr    error
	statsPeriod []apiclient.Period
	settings    apiclient.DiarySettings
	putReqs     []apiclient.PutDiarySettings
	// группированный список и экран франшизы дневника
	groups           *apiclient.GroupedPage
	groupsErr        error
	groupCalls       []listCall
	franchiseView    *apiclient.FranchiseView
	franchiseViewErr error
	franchiseViews   []int64
	neighbors        *apiclient.EntryNeighbors
	watchLink        *apiclient.WatchLink
	watchLinkErr     error // ответ WatchLinkGet
	watchPutErr      error
	watchPuts        []string // тексты, ушедшие в WatchLinkPut
	watchDeletes     []int64
	listViewState    *apiclient.ListView
	listViewSets     []apiclient.ListView
	facets           *apiclient.DiaryFacets
	notifyState      *apiclient.TitleNotify
	notifyErr        error
	notifyCalls      []string // «sub:<id>:<with_dub>», «unsub:<id>»
	leadErr          error
	leadCalls        []string
	ackErr           error
	ackCalls         []string // «<id>:<action>»
	addAllRes        *apiclient.AddAllResult
	addAllErr        error
	addAllCalls      []int64
	srcAddAllCalls   []string // «источник:id:статус» вызовов «весь состав» из карточки франшизы в поиске
	settingsErr      error
	setCalls         [][2]bool

	importStartRes *apiclient.ImportJob
	importStartErr error
	importStarts   []string
	// файловый импорт: имя файла и принятое тело; результат — importStartRes или importStartErr
	fileNames      []string
	fileBodies     [][]byte
	importSources  []string
	importGets     []*apiclient.ImportJob // ответы по очереди; последний повторяется
	importGetErr   error
	importActive   *apiclient.ImportJob
	importGetCalls int

	fr *fakeFriends // друзья (friends_test.go)

	notifyList    *apiclient.Subscriptions // подписки на выход серий
	notifyListErr error

	// источник данных тайтла и франшизы
	titleSrcOffer *apiclient.FranchiseOffer
	titleSrcErr   error
	titleSrcCalls []string // «<тайтл>:<источник>»
	frSrcCalls    []string // «<франшиза>:<источник>»
	frSrcMissing  int64    // сколько тайтлов остались без данных источника
}

type sourceCall struct {
	Source, Q string
	Page      int64
}

type listCall struct {
	Status string
	Sort   apiclient.Sort
	Cursor string
	Genre  int64
	Rating int64
}

type patchCall struct {
	TitleID int64
	Body    string
}

func (f *fakeAPI) rec(name string) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.calls = append(f.calls, name)
}

// section запоминает обращения к разделу «Манга».
func (f *fakeAPI) section(name string, media apiclient.MediaType) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if media == manga {
		f.mangaCalls = append(f.mangaCalls, name)
	}
}

func (f *fakeAPI) called(name string) int {
	f.mu.Lock()
	defer f.mu.Unlock()
	n := 0
	for _, c := range f.calls {
		if c == name {
			n++
		}
	}
	return n
}

func (f *fakeAPI) BotState(_ context.Context, req apiclient.BotStateRequest) (*apiclient.BotState, error) {
	f.mu.Lock()
	f.states = append(f.states, req)
	f.mu.Unlock()
	return &apiclient.BotState{BotCode: "diary", Status: "active"}, nil
}
func (f *fakeAPI) Bots(context.Context) ([]apiclient.BotInfo, error) { return f.bots, nil }
func (f *fakeAPI) DiarySummary(_ context.Context, media apiclient.MediaType) (*apiclient.Summary, error) {
	f.rec("DiarySummary")
	s := f.summary
	if media == manga {
		s = f.mangaSummary
	}
	return &s, f.summaryErr
}

// catalog — ответ каталога, как его отдаёт общий поиск API.
func (f *fakeAPI) catalog(q string, page int64) (*apiclient.SourceSearchPage, error) {
	f.rec("Search")
	if f.onSearch != nil {
		f.onSearch()
	}
	f.mu.Lock()
	f.searchQs = append(f.searchQs, q)
	f.mu.Unlock()
	if f.searchErr != nil {
		return nil, f.searchErr
	}
	res := &apiclient.SourceSearchPage{Source: catalogSource, Status: apiclient.SearchStatusEmpty, Page: page}
	if f.search == nil || len(f.search.Items) == 0 {
		return res, nil
	}
	res.Status, res.HasMore = apiclient.SearchStatusOk, f.search.HasMore
	for _, it := range f.search.Items {
		res.Items = append(res.Items, apiclient.SourceHit{
			Source: catalogSource, ExternalId: strconv.FormatInt(it.Id, 10), TitleId: &it.Id, DisplayName: it.Name, Kind: it.Kind, Year: it.Year, InDiary: it.InDiary,
		})
	}
	return res, nil
}
func (f *fakeAPI) SearchSources(context.Context) (*apiclient.SourceList, error) {
	f.rec("SearchSources")
	if f.sources == nil {
		return &apiclient.SourceList{}, f.sourcesErr
	}
	return f.sources, f.sourcesErr
}
func (f *fakeAPI) SearchSource(_ context.Context, media apiclient.MediaType, source, q string, page, _ int64, group bool) (*apiclient.SourceSearchPage, error) {
	f.section("SearchSource", media)
	if source == catalogSource {
		return f.catalog(q, page)
	}
	if source == "" { // где искать, решает API: каталог, а если там пусто — источник по умолчанию
		res, err := f.catalog(q, page)
		if err != nil || res.Status == apiclient.SearchStatusOk || f.sources == nil || f.sources.DefaultSource == nil {
			return res, err
		}
		source = *f.sources.DefaultSource
	}
	f.rec("SearchSource")
	f.mu.Lock()
	defer f.mu.Unlock()
	f.sourceCalls = append(f.sourceCalls, sourceCall{source, q, page})
	f.sourceGroup = append(f.sourceGroup, group)
	if f.onSource != nil {
		f.mu.Unlock()
		f.onSource()
		f.mu.Lock()
	}
	if f.sourceErr != nil {
		return nil, f.sourceErr
	}
	if r := f.sourceRes[source]; r != nil {
		return r, nil
	}
	return &apiclient.SourceSearchPage{Source: source, Status: apiclient.SearchStatusEmpty, Page: page}, nil
}
func (f *fakeAPI) SourceFranchise(_ context.Context, source, id string, page, _ int64) (*apiclient.FranchisePage, error) {
	f.rec("SourceFranchise")
	f.mu.Lock()
	defer f.mu.Unlock()
	f.franchiseCalls = append(f.franchiseCalls, sourceCall{source, id, page})
	if f.franchiseErr != nil {
		return nil, f.franchiseErr
	}
	if r := f.franchiseRes[source+":"+id]; r != nil {
		return r, nil
	}
	return &apiclient.FranchisePage{Source: source, Status: apiclient.SearchStatusEmpty, Page: page}, nil
}
func (f *fakeAPI) SourceTitle(_ context.Context, media apiclient.MediaType, source, id string) (*apiclient.SourceCard, error) {
	f.rec("SourceTitle")
	f.section("SourceTitle", media)
	f.mu.Lock()
	f.srcCardReqs = append(f.srcCardReqs, [2]string{source, id})
	f.mu.Unlock()
	return f.srcCard, f.srcCardErr
}
func (f *fakeAPI) DiaryAddFromSource(_ context.Context, req apiclient.AddFromSource) (*apiclient.CreateResult, error) {
	f.rec("DiaryAddFromSource")
	f.mu.Lock()
	f.srcAddReqs = append(f.srcAddReqs, req)
	f.mu.Unlock()
	return f.srcAddRes, f.srcAddErr
}
func (f *fakeAPI) DubSubscriptions(context.Context) (*apiclient.DubSubscriptions, error) {
	f.rec("DubSubscriptions")
	return f.dubList, f.dubListErr
}
func (f *fakeAPI) DubSubscribe(_ context.Context, id int64) (*apiclient.DubSubscribeResult, error) {
	f.rec("DubSubscribe")
	f.mu.Lock()
	f.dubSubs = append(f.dubSubs, id)
	f.mu.Unlock()
	return &apiclient.DubSubscribeResult{Created: true}, f.dubSubErr
}
func (f *fakeAPI) DubUnsubscribe(_ context.Context, id int64) error {
	f.rec("DubUnsubscribe")
	f.mu.Lock()
	f.dubUnsubs = append(f.dubUnsubs, id)
	f.mu.Unlock()
	return f.dubSubErr
}
func (f *fakeAPI) Title(context.Context, int64) (*apiclient.TitleCard, error) {
	f.rec("Title")
	return f.card, f.cardErr
}
func (f *fakeAPI) DiaryList(_ context.Context, media apiclient.MediaType, st *apiclient.Status, sort apiclient.Sort, genre, rating int64, cursor string, _ int64) (*apiclient.EntryPage, error) {
	f.rec("DiaryList")
	f.section("DiaryList", media)
	c := listCall{Sort: sort, Cursor: cursor, Genre: genre, Rating: rating}
	if st != nil {
		c.Status = string(*st)
	}
	f.mu.Lock()
	f.listCalls = append(f.listCalls, c)
	f.mu.Unlock()
	return f.list, f.listErr
}
func (f *fakeAPI) DiaryAdd(_ context.Context, req apiclient.CreateEntry) (*apiclient.CreateResult, error) {
	f.rec("DiaryAdd")
	f.mu.Lock()
	f.addReqs = append(f.addReqs, req)
	f.mu.Unlock()
	return f.addRes, f.addErr
}
func (f *fakeAPI) DiaryEntry(context.Context, int64) (*apiclient.Entry, error) {
	f.rec("DiaryEntry")
	return f.entry, f.entryErr
}
func (f *fakeAPI) AnswerMangaInvite(_ context.Context, id int64, answer apiclient.InviteAnswer) (*apiclient.InviteAnswered, error) {
	f.rec("AnswerMangaInvite:" + strconv.FormatInt(id, 10) + ":" + string(answer))
	if f.invited == nil {
		return &apiclient.InviteAnswered{}, nil
	}
	return f.invited, nil
}
func (f *fakeAPI) MarkKnownRead(_ context.Context, id int64) (*apiclient.Entry, error) {
	f.rec("MarkKnownRead:" + strconv.FormatInt(id, 10))
	return f.patchRes, nil
}
func (f *fakeAPI) DiaryPatch(_ context.Context, id int64, pt apiclient.EntryPatch) (*apiclient.Entry, error) {
	f.rec("DiaryPatch")
	body, _ := json.Marshal(pt)
	f.mu.Lock()
	f.patches = append(f.patches, patchCall{id, string(body)})
	f.mu.Unlock()
	return f.patchRes, f.patchErr
}
func (f *fakeAPI) DiaryDelete(_ context.Context, id int64) error {
	f.rec("DiaryDelete")
	f.mu.Lock()
	f.deleted = append(f.deleted, id)
	f.mu.Unlock()
	return f.delErr
}

func (f *fakeAPI) DiaryStats(_ context.Context, media apiclient.MediaType, period apiclient.Period) (*apiclient.Stats, error) {
	f.rec("DiaryStats")
	f.section("DiaryStats", media)
	f.mu.Lock()
	f.statsPeriod = append(f.statsPeriod, period)
	f.mu.Unlock()
	return f.stats, f.statsErr
}
func (f *fakeAPI) DiarySettings(context.Context) (*apiclient.DiarySettings, error) {
	f.rec("DiarySettings")
	st := f.settings
	return &st, f.settingsErr
}
func (f *fakeAPI) DiarySetSettings(_ context.Context, req apiclient.PutDiarySettings) (*apiclient.DiarySettings, error) {
	f.rec("DiarySetSettings")
	f.mu.Lock()
	f.setCalls = append(f.setCalls, [2]bool{req.ListPublic, req.NotifyNewEpisodes})
	f.putReqs = append(f.putReqs, req)
	f.mu.Unlock()
	if f.settingsErr != nil {
		return nil, f.settingsErr
	}
	// как у API: отсутствующие необязательные поля не меняются, пустая строка сбрасывает источник
	f.settings.ListPublic, f.settings.NotifyNewEpisodes = req.ListPublic, req.NotifyNewEpisodes
	if req.GroupFranchises != nil {
		f.settings.GroupFranchises = *req.GroupFranchises
	}
	if req.MainStoryOnly != nil {
		f.settings.MainStoryOnly = *req.MainStoryOnly
	}
	if req.PreferredSource != nil {
		if *req.PreferredSource == "" {
			f.settings.PreferredSource = nil
		} else {
			v := *req.PreferredSource
			f.settings.PreferredSource = &v
		}
	}
	st := f.settings
	return &st, nil
}

func (f *fakeAPI) DiaryGroups(_ context.Context, st *apiclient.Status, sort apiclient.Sort, genre, rating int64, cursor string, _ int64) (*apiclient.GroupedPage, error) {
	f.rec("DiaryGroups")
	c := listCall{Sort: sort, Cursor: cursor, Genre: genre, Rating: rating}
	if st != nil {
		c.Status = string(*st)
	}
	f.mu.Lock()
	f.groupCalls = append(f.groupCalls, c)
	f.mu.Unlock()
	return f.groups, f.groupsErr
}

func (f *fakeAPI) DiaryAddFranchise(_ context.Context, id int64, st *apiclient.Status) (*apiclient.AddAllResult, error) {
	f.rec("DiaryAddFranchise")
	f.mu.Lock()
	f.addAllCalls = append(f.addAllCalls, id)
	f.mu.Unlock()
	return f.addAllRes, f.addAllErr
}

func (f *fakeAPI) DiaryAddFranchiseFromSource(_ context.Context, source, id string, st *apiclient.Status) (*apiclient.AddAllResult, error) {
	f.rec("DiaryAddFranchiseFromSource")
	status := ""
	if st != nil {
		status = string(*st)
	}
	f.mu.Lock()
	f.srcAddAllCalls = append(f.srcAddAllCalls, source+":"+id+":"+status)
	f.mu.Unlock()
	return f.addAllRes, f.addAllErr
}

func (f *fakeAPI) DiaryFranchise(_ context.Context, id int64) (*apiclient.FranchiseView, error) {
	f.rec("DiaryFranchise")
	f.mu.Lock()
	f.franchiseViews = append(f.franchiseViews, id)
	f.mu.Unlock()
	return f.franchiseView, f.franchiseViewErr
}

func (f *fakeAPI) ImportStart(_ context.Context, media apiclient.MediaType, source, username string) (*apiclient.ImportJob, error) {
	f.rec("ImportStart")
	f.section("ImportStart", media)
	f.mu.Lock()
	f.importStarts = append(f.importStarts, username)
	f.importSources = append(f.importSources, source)
	f.mu.Unlock()
	return f.importStartRes, f.importStartErr
}
func (f *fakeAPI) ImportStartFile(_ context.Context, name string, body io.Reader) (*apiclient.ImportJob, error) {
	f.rec("ImportStartFile")
	data, _ := io.ReadAll(body)
	f.mu.Lock()
	f.fileNames = append(f.fileNames, name)
	f.fileBodies = append(f.fileBodies, data)
	f.mu.Unlock()
	return f.importStartRes, f.importStartErr
}
func (f *fakeAPI) ImportGet(context.Context, string) (*apiclient.ImportJob, error) {
	f.rec("ImportGet")
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.importGetErr != nil {
		return nil, f.importGetErr
	}
	i := min(f.importGetCalls, len(f.importGets)-1)
	f.importGetCalls++
	return f.importGets[i], nil
}
func (f *fakeAPI) ImportActive(context.Context) (*apiclient.ImportJob, error) {
	f.rec("ImportActive")
	return f.importActive, nil
}

// fakeTG — заглушка Telegram: запись всего показанного и настраиваемые отказы.
type fakeTG struct {
	mu       sync.Mutex
	nextID   int
	sent     []*bot.SendMessageParams
	photos   []*bot.SendPhotoParams
	riches   []*bot.SendRichMessageParams
	edits    []*bot.EditMessageTextParams
	captions []*bot.EditMessageCaptionParams
	deleted  []int
	answers  []string

	// chats — что отвечает getChat по идентификатору (нет записи — ошибка); chatCalls — сколько раз спрашивали.
	chats     map[int64]*models.ChatFullInfo
	chatCalls int

	photoErr   error
	sendErr    error
	richErr    error
	editErr    error
	captionErr error
}

func newFakeTG() *fakeTG { return &fakeTG{nextID: 100} }

func (t *fakeTG) id() int {
	t.nextID++
	return t.nextID
}

func (t *fakeTG) SendMessage(_ context.Context, pr *bot.SendMessageParams) (*models.Message, error) {
	if t.sendErr != nil {
		return nil, t.sendErr
	}
	t.mu.Lock()
	defer t.mu.Unlock()
	t.sent = append(t.sent, pr)
	return &models.Message{ID: t.id()}, nil
}
func (t *fakeTG) SendRichMessage(_ context.Context, pr *bot.SendRichMessageParams) (*models.Message, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.richErr != nil {
		return nil, t.richErr
	}
	t.riches = append(t.riches, pr)
	return &models.Message{ID: t.id(), RichMessage: &models.RichMessage{}}, nil
}
func (t *fakeTG) SendPhoto(_ context.Context, pr *bot.SendPhotoParams) (*models.Message, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.photos = append(t.photos, pr)
	if t.photoErr != nil {
		return nil, t.photoErr
	}
	id := t.id()
	return &models.Message{ID: id, Photo: []models.PhotoSize{{FileID: "small"}, {FileID: "file-" + string(rune('a'+id%26))}}}, nil
}
func (t *fakeTG) EditMessageText(_ context.Context, pr *bot.EditMessageTextParams) (*models.Message, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.edits = append(t.edits, pr)
	if t.editErr != nil {
		return nil, t.editErr
	}
	return &models.Message{ID: pr.MessageID}, nil
}
func (t *fakeTG) EditMessageCaption(_ context.Context, pr *bot.EditMessageCaptionParams) (*models.Message, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.captions = append(t.captions, pr)
	if t.captionErr != nil {
		return nil, t.captionErr
	}
	return &models.Message{ID: pr.MessageID, Photo: []models.PhotoSize{{FileID: "x"}}}, nil
}
func (t *fakeTG) DeleteMessage(_ context.Context, pr *bot.DeleteMessageParams) (bool, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.deleted = append(t.deleted, pr.MessageID)
	return true, nil
}
func (t *fakeTG) AnswerCallbackQuery(_ context.Context, pr *bot.AnswerCallbackQueryParams) (bool, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.answers = append(t.answers, pr.Text)
	return true, nil
}

func (t *fakeTG) GetChat(_ context.Context, pr *bot.GetChatParams) (*models.ChatFullInfo, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.chatCalls++
	id, _ := pr.ChatID.(int64)
	if c, ok := t.chats[id]; ok {
		return c, nil
	}
	return nil, errors.New("Bad Request: chat not found")
}

type testBot struct {
	*Bot
	api   *fakeAPI
	tg    *fakeTG
	store *memStore
}

func newTestBot() *testBot {
	api := &fakeAPI{
		summary: apiclient.Summary{
			Counts: apiclient.StatusCounts{Watching: 2, Planned: 1, Completed: 3},
			Total:  6, Used: 6, Limit: p(int64(300)), Remaining: p(int64(294)),
		},
		bots: []apiclient.BotInfo{{Code: "hub", Url: p("https://t.me/anime_hub_bot")}},
	}
	tg := newFakeTG()
	st := newMemStore()
	log := slog.New(slog.NewTextHandler(io.Discard, nil))
	b := &Bot{api: api, tg: tg, store: st, log: log, noRich: true, mw: botmw.New(botmw.Config{API: api, BotCode: "diary", Log: log})}
	return &testBot{Bot: b, api: api, tg: tg, store: st}
}

func (b *testBot) ctx() context.Context {
	s := &botmw.Session{TelegramID: testUser, ChatID: testUser, Lang: "ru", RequestID: "req-test"}
	return botmw.ContextWithSession(apiclient.WithUser(context.Background(), testUser), s)
}

func msgUpdate(text string) *models.Update {
	return &models.Update{Message: &models.Message{ID: 7, Text: text, From: &models.User{ID: testUser}, Chat: models.Chat{ID: testUser, Type: models.ChatTypePrivate}}}
}

// cbUpdate — нажатие кнопки на сообщении с номером msgID; photo — сообщение является фото.
func cbUpdate(data string, msgID int, photo bool) *models.Update {
	m := &models.Message{ID: msgID, Chat: models.Chat{ID: testUser, Type: models.ChatTypePrivate}}
	if photo {
		m.Photo = []models.PhotoSize{{FileID: "f"}}
	}
	return &models.Update{CallbackQuery: &models.CallbackQuery{ID: "cb", From: models.User{ID: testUser}, Data: data, Message: models.MaybeInaccessibleMessage{Message: m}}}
}

func (b *testBot) press(data string, msgID int, photo bool) {
	b.dispatch(b.ctx(), cbUpdate(data, msgID, photo))
}
func (b *testBot) say(text string) { b.dispatch(b.ctx(), msgUpdate(text)) }

// shownText собирает весь показанный текст (для поиска подстрок).
func (t *fakeTG) shownText() string {
	t.mu.Lock()
	defer t.mu.Unlock()
	var parts []string
	for _, m := range t.sent {
		parts = append(parts, m.Text)
	}
	for _, m := range t.edits {
		parts = append(parts, m.Text)
	}
	for _, m := range t.photos {
		parts = append(parts, m.Caption)
	}
	for _, m := range t.captions {
		parts = append(parts, m.Caption)
	}
	return strings.Join(parts, "\n---\n")
}

func (t *fakeTG) count() int {
	t.mu.Lock()
	defer t.mu.Unlock()
	return len(t.sent) + len(t.photos) + len(t.edits) + len(t.captions)
}

// фикстуры данных

func titleBrief(id int64, name string, total *int32, aired int32, rel string) apiclient.TitleBrief {
	return apiclient.TitleBrief{Id: id, Name: name, NameOrig: name + " (orig)", ReleaseStatus: rel, EpisodesTotal: total,
		EpisodesAired: aired, Kind: p("tv"), Year: p(int32(2020)), PosterUrl: p("https://img.example/p.jpg"), Score: p(8.5)}
}

func entryFix(id int64, status apiclient.Status, progress int32, total *int32) *apiclient.Entry {
	return &apiclient.Entry{Title: titleBrief(id, "Врата Штейна", total, 24, "released"), Status: status, Progress: progress,
		UpdatedAt: time.Now()}
}

func cardFix(id int64, entry *apiclient.EntryData) *apiclient.TitleCard {
	return &apiclient.TitleCard{
		Title: apiclient.TitleDetails{Id: id, Name: "Врата Штейна", NameOrig: "Steins;Gate", Kind: p("tv"), Year: p(int32(2011)),
			EpisodesTotal: p(int32(24)), EpisodesAired: 24, ReleaseStatus: "released", Score: p(9.07), PosterUrl: p("https://img.example/sg.jpg")},
		Entry: entry,
	}
}

// editTexts — тексты всех правок сообщений (безопасно при обновлениях из фоновой горутины).
func (t *fakeTG) editTexts() []string {
	t.mu.Lock()
	defer t.mu.Unlock()
	var out []string
	for _, e := range t.edits {
		out = append(out, e.Text)
	}
	return out
}

func (t *fakeTG) sentCount() int {
	t.mu.Lock()
	defer t.mu.Unlock()
	return len(t.sent)
}

func (f *fakeAPI) importGetCount() int {
	f.mu.Lock()
	defer f.mu.Unlock()
	return f.importGetCalls
}

func eventually(t *testing.T, what string, cond func() bool) {
	t.Helper()
	deadline := time.Now().Add(3 * time.Second)
	for time.Now().Before(deadline) {
		if cond() {
			return
		}
		time.Sleep(5 * time.Millisecond)
	}
	t.Fatalf("не дождались: %s", what)
}

func importJob(status string, total, processed int32) *apiclient.ImportJob {
	var id openapi_types.UUID
	_ = id.UnmarshalText([]byte("6e068cea-75fe-45e6-839d-ad5a05c20925"))
	return &apiclient.ImportJob{Id: id, Source: "shikimori", Username: "morr", Status: status, Total: total, Processed: processed,
		Added: processed, CreatedAt: time.Now()}
}

// shown — то, что человек увидит на экране: текст без разметки (для экранов с MarkdownV2 это Plain).
func shown(v View) string {
	if v.Markdown && v.Plain != "" {
		return v.Plain
	}
	return v.Text
}

// sentOrEdited — клавиатуры всех показанных экранов одной строкой (callback_data, подписи, стили) для поиска подстрокой.
func (t *fakeTG) sentOrEdited() any {
	t.mu.Lock()
	defer t.mu.Unlock()
	var out []string
	dump := func(m any) {
		if kb, ok := m.(*models.InlineKeyboardMarkup); ok && kb != nil {
			for _, row := range kb.InlineKeyboard {
				for _, b := range row {
					out = append(out, b.Text+"|"+b.CallbackData+"|"+b.Style)
				}
			}
		}
	}
	for _, m := range t.sent {
		dump(m.ReplyMarkup)
	}
	for _, m := range t.edits {
		dump(m.ReplyMarkup)
	}
	for _, m := range t.photos {
		dump(m.ReplyMarkup)
	}
	for _, m := range t.captions {
		dump(m.ReplyMarkup)
	}
	return strings.Join(out, "\n")
}

func notifyFix(subscribed bool) *apiclient.TitleNotify {
	return &apiclient.TitleNotify{
		TitleId: 7, Available: true, Subscribed: subscribed,
		Settings: apiclient.NotifySettings{LeadMinutes: 15, DefaultLeadMinutes: 15, MaxLeadMinutes: 180},
	}
}

func (f *fakeAPI) NotifyTitle(_ context.Context, id int64) (*apiclient.TitleNotify, error) {
	f.rec("NotifyTitle")
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.notifyErr != nil {
		return nil, f.notifyErr
	}
	if f.notifyState == nil {
		return notifyFix(false), nil
	}
	st := *f.notifyState
	return &st, nil
}

func (f *fakeAPI) NotifySubscribe(_ context.Context, id int64, withDub *bool) (*apiclient.TitleNotify, error) {
	f.rec("NotifySubscribe")
	f.mu.Lock()
	defer f.mu.Unlock()
	dub := "-"
	if withDub != nil {
		dub = strconv.FormatBool(*withDub)
	}
	f.notifyCalls = append(f.notifyCalls, "sub:"+strconv.FormatInt(id, 10)+":"+dub)
	if f.notifyErr != nil {
		return nil, f.notifyErr
	}
	if f.notifyState == nil {
		f.notifyState = notifyFix(false)
	}
	f.notifyState.Subscribed = true
	if withDub != nil {
		f.notifyState.WithDub = *withDub
	}
	st := *f.notifyState
	return &st, nil
}

func (f *fakeAPI) NotifyUnsubscribe(_ context.Context, id int64) error {
	f.rec("NotifyUnsubscribe")
	f.mu.Lock()
	defer f.mu.Unlock()
	f.notifyCalls = append(f.notifyCalls, "unsub:"+strconv.FormatInt(id, 10))
	if f.notifyErr != nil {
		return f.notifyErr
	}
	if f.notifyState != nil {
		f.notifyState.Subscribed = false
	}
	return nil
}

func (f *fakeAPI) NotifySettings(context.Context) (*apiclient.NotifySettings, error) {
	f.rec("NotifySettings")
	st := notifyFix(false).Settings
	return &st, nil
}

func (f *fakeAPI) NotifySetLead(_ context.Context, text string) (*apiclient.NotifySettings, error) {
	f.rec("NotifySetLead")
	f.mu.Lock()
	defer f.mu.Unlock()
	f.leadCalls = append(f.leadCalls, text)
	if f.leadErr != nil {
		return nil, f.leadErr
	}
	if f.notifyState == nil {
		f.notifyState = notifyFix(false)
	}
	f.notifyState.Settings.LeadMinutes = 85
	st := f.notifyState.Settings
	return &st, nil
}

func (f *fakeAPI) NotifyAck(_ context.Context, id int64, action apiclient.AckAction) (*apiclient.AckResult, error) {
	f.rec("NotifyAck")
	f.mu.Lock()
	defer f.mu.Unlock()
	f.ackCalls = append(f.ackCalls, strconv.FormatInt(id, 10)+":"+string(action))
	if f.ackErr != nil {
		return nil, f.ackErr
	}
	return &apiclient.AckResult{TitleId: 7, Unsubscribed: action == apiclient.AckActionUnsubscribe}, nil
}

func (f *fakeAPI) EntryNeighbors(_ context.Context, id int64) (*apiclient.EntryNeighbors, error) {
	f.rec("EntryNeighbors")
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.neighbors == nil {
		return &apiclient.EntryNeighbors{}, nil
	}
	n := *f.neighbors
	return &n, nil
}

func (f *fakeAPI) WatchLinkGet(context.Context, int64) (*apiclient.WatchLink, error) {
	f.rec("WatchLinkGet")
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.watchLinkErr != nil {
		return nil, f.watchLinkErr
	}
	if f.watchLink == nil {
		return nil, nil
	}
	l := *f.watchLink
	return &l, nil
}

func (f *fakeAPI) WatchLinkPut(_ context.Context, _ int64, url string) (*apiclient.WatchLink, error) {
	f.rec("WatchLinkPut")
	f.mu.Lock()
	defer f.mu.Unlock()
	f.watchPuts = append(f.watchPuts, url)
	if f.watchPutErr != nil {
		return nil, f.watchPutErr
	}
	f.watchLink = &apiclient.WatchLink{Url: url, Host: "site.example", Status: apiclient.SitePending}
	l := *f.watchLink
	return &l, nil
}

func (f *fakeAPI) WatchLinkDelete(_ context.Context, id int64) error {
	f.rec("WatchLinkDelete")
	f.mu.Lock()
	defer f.mu.Unlock()
	f.watchDeletes = append(f.watchDeletes, id)
	f.watchLink = nil
	return nil
}

func (f *fakeAPI) DiaryListView(context.Context) (*apiclient.ListView, error) {
	f.rec("DiaryListView")
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.listViewState == nil {
		return &apiclient.ListView{Sort: apiclient.Recent}, nil
	}
	v := *f.listViewState
	return &v, nil
}

func (f *fakeAPI) DiarySetListView(_ context.Context, v apiclient.ListView) (*apiclient.ListView, error) {
	f.rec("DiarySetListView")
	f.mu.Lock()
	defer f.mu.Unlock()
	f.listViewSets = append(f.listViewSets, v)
	f.listViewState = &v
	return &v, nil
}

func (f *fakeAPI) DiaryFacets(_ context.Context, _ apiclient.MediaType, st *apiclient.Status, genre int64) (*apiclient.DiaryFacets, error) {
	f.rec("DiaryFacets")
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.facets == nil {
		return &apiclient.DiaryFacets{}, nil
	}
	return f.facets, nil
}

func (f *fakeAPI) TitleSetSource(_ context.Context, id int64, source string) (*apiclient.TitleSourceResult, error) {
	f.rec("TitleSetSource")
	f.mu.Lock()
	defer f.mu.Unlock()
	f.titleSrcCalls = append(f.titleSrcCalls, strconv.FormatInt(id, 10)+":"+source)
	if f.titleSrcErr != nil {
		return nil, f.titleSrcErr
	}
	res := &apiclient.TitleSourceResult{TitleId: id, Franchise: f.titleSrcOffer}
	if source != "" {
		res.Source = &source
	}
	return res, nil
}

func (f *fakeAPI) FranchiseSetSource(_ context.Context, id int64, source string) (*apiclient.FranchiseSourceResult, error) {
	f.rec("FranchiseSetSource")
	f.mu.Lock()
	defer f.mu.Unlock()
	f.frSrcCalls = append(f.frSrcCalls, strconv.FormatInt(id, 10)+":"+source)
	return &apiclient.FranchiseSourceResult{Updated: 3, Missing: f.frSrcMissing}, nil
}

func (f *fakeAPI) NotifySubscriptions(context.Context) (*apiclient.Subscriptions, error) {
	f.rec("NotifySubscriptions")
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.notifyListErr != nil {
		return nil, f.notifyListErr
	}
	if f.notifyList == nil {
		return &apiclient.Subscriptions{}, nil
	}
	return f.notifyList, nil
}
