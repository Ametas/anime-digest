package main

import (
	"context"
	"errors"
	"io"
	"log/slog"
	"sync"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/ametas/anime-digest/libs/go/spa"
)

func p[T any](v T) *T { return &v }

// fakeAPI — заглушка клиента API: настраиваемые ответы и запись вызовов.
type fakeAPI struct {
	mu    sync.Mutex
	calls []string
	users []int64 // Telegram id из контекста каждого вызова

	profile apiclient.Profile
	ent     apiclient.Entitlements
	plans   []apiclient.PlanInfo
	bots    []apiclient.BotInfo
	ref     apiclient.ReferralInfo

	invoice    *apiclient.Invoice
	invoiceErr error
	preDec     *apiclient.PreCheckoutDecision
	preErr     error
	preBlock   bool // PreCheckout висит до отмены контекста
	preReqs    []apiclient.PreCheckoutRequest

	recorded    *apiclient.RecordedPayment
	recordErr   error
	recordedReq []apiclient.SuccessfulPaymentRequest

	refundErr error
	refunds   []string
	lookup    *apiclient.PaymentLookup
	lookupErr error

	paySub    *apiclient.PaymentSubscription
	paySubErr error

	autoRenew    []autoRenewCall
	autoRenewErr error

	patched []apiclient.PatchProfile
	patchE  error
	puts    []apiclient.PutSettings
	putErr  error

	supportHead   int64 // шапка открытого обращения; 0 — её ещё нет
	supportTopics []apiclient.SupportTopic
	supportPosts  [][3]int64 // обращение, пост, сообщение человека
	supportErr    error
	recipient     *apiclient.SupportRecipient // nil — пост не из обращений
	closed        []int64
}

type autoRenewCall struct {
	Auto   bool
	Reason string
}

func (f *fakeAPI) rec(ctx context.Context, name string) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.calls = append(f.calls, name)
	id, _ := apiclient.UserFrom(ctx)
	f.users = append(f.users, id)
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

func (f *fakeAPI) BotState(ctx context.Context, _ apiclient.BotStateRequest) (*apiclient.BotState, error) {
	f.rec(ctx, "BotState")
	return &apiclient.BotState{BotCode: "hub", Status: "active"}, nil
}
func (f *fakeAPI) Bots(ctx context.Context) ([]apiclient.BotInfo, error) {
	f.rec(ctx, "Bots")
	return f.bots, nil
}
func (f *fakeAPI) Me(ctx context.Context) (*apiclient.Profile, error) {
	f.rec(ctx, "Me")
	pr := f.profile
	return &pr, nil
}
func (f *fakeAPI) PatchMe(ctx context.Context, pp apiclient.PatchProfile) (*apiclient.Profile, error) {
	f.rec(ctx, "PatchMe")
	f.mu.Lock()
	f.patched = append(f.patched, pp)
	f.mu.Unlock()
	if f.patchE != nil {
		return nil, f.patchE
	}
	if pp.Timezone != nil {
		f.profile.Timezone = *pp.Timezone
	}
	pr := f.profile
	return &pr, nil
}
func (f *fakeAPI) PutSettings(ctx context.Context, s apiclient.PutSettings) (*apiclient.Settings, error) {
	f.rec(ctx, "PutSettings")
	f.mu.Lock()
	f.puts = append(f.puts, s)
	f.mu.Unlock()
	if f.putErr != nil {
		return nil, f.putErr
	}
	f.profile.Settings = apiclient.Settings{DigestTime: s.DigestTime, NotificationsEnabled: s.NotificationsEnabled, QuietFrom: s.QuietFrom, QuietTo: s.QuietTo}
	return &f.profile.Settings, nil
}
func (f *fakeAPI) Entitlements(ctx context.Context) (*apiclient.Entitlements, error) {
	f.rec(ctx, "Entitlements")
	e := f.ent
	return &e, nil
}
func (f *fakeAPI) Referrals(ctx context.Context) (*apiclient.ReferralInfo, error) {
	f.rec(ctx, "Referrals")
	r := f.ref
	return &r, nil
}
func (f *fakeAPI) Plans(ctx context.Context) ([]apiclient.PlanInfo, error) {
	f.rec(ctx, "Plans")
	return f.plans, nil
}
func (f *fakeAPI) CreateInvoice(ctx context.Context, plan string) (*apiclient.Invoice, error) {
	f.rec(ctx, "CreateInvoice:"+plan)
	return f.invoice, f.invoiceErr
}
func (f *fakeAPI) PreCheckout(ctx context.Context, req apiclient.PreCheckoutRequest) (*apiclient.PreCheckoutDecision, error) {
	f.rec(ctx, "PreCheckout")
	f.mu.Lock()
	f.preReqs = append(f.preReqs, req)
	f.mu.Unlock()
	if f.preBlock {
		<-ctx.Done()
		return nil, ctx.Err()
	}
	return f.preDec, f.preErr
}
func (f *fakeAPI) RecordPayment(ctx context.Context, req apiclient.SuccessfulPaymentRequest) (*apiclient.RecordedPayment, error) {
	f.rec(ctx, "RecordPayment")
	f.mu.Lock()
	f.recordedReq = append(f.recordedReq, req)
	f.mu.Unlock()
	return f.recorded, f.recordErr
}
func (f *fakeAPI) Refund(ctx context.Context, charge, _ string) (*apiclient.RefundResult, error) {
	f.rec(ctx, "Refund")
	f.mu.Lock()
	f.refunds = append(f.refunds, charge)
	f.mu.Unlock()
	return &apiclient.RefundResult{}, f.refundErr
}
func (f *fakeAPI) PaymentByCharge(ctx context.Context, _ string) (*apiclient.PaymentLookup, error) {
	f.rec(ctx, "PaymentByCharge")
	return f.lookup, f.lookupErr
}
func (f *fakeAPI) PaymentSubscription(ctx context.Context) (*apiclient.PaymentSubscription, error) {
	f.rec(ctx, "PaymentSubscription")
	return f.paySub, f.paySubErr
}
func (f *fakeAPI) SetAutoRenew(ctx context.Context, auto bool, reason string) (*apiclient.SubscriptionInfo, error) {
	f.rec(ctx, "SetAutoRenew")
	f.mu.Lock()
	f.autoRenew = append(f.autoRenew, autoRenewCall{auto, reason})
	f.mu.Unlock()
	return &apiclient.SubscriptionInfo{AutoRenew: auto}, f.autoRenewErr
}

func (f *fakeAPI) SupportOpen(ctx context.Context, topic apiclient.SupportTopic) (*apiclient.SupportTicket, error) {
	f.rec(ctx, "SupportOpen")
	f.supportTopics = append(f.supportTopics, topic)
	t := &apiclient.SupportTicket{Id: 12}
	if f.supportHead != 0 {
		t.HeadMessageId = p(f.supportHead)
	}
	return t, f.supportErr
}
func (f *fakeAPI) SupportAddPost(ctx context.Context, ticket, post, message int64) error {
	f.rec(ctx, "SupportAddPost")
	f.supportPosts = append(f.supportPosts, [3]int64{ticket, post, message})
	if message == 0 {
		f.supportHead = post
	}
	return nil
}
func (f *fakeAPI) SupportRecipient(ctx context.Context, _ int64) (*apiclient.SupportRecipient, error) {
	f.rec(ctx, "SupportRecipient")
	if f.recipient == nil {
		return nil, problem("not_found")
	}
	return f.recipient, f.supportErr
}
func (f *fakeAPI) SupportClose(ctx context.Context, ticket int64) error {
	f.rec(ctx, "SupportClose")
	f.closed = append(f.closed, ticket)
	return f.supportErr
}

// fakeTG — заглушка Telegram: запись вызовов и настраиваемые ошибки.
type fakeTG struct {
	mu        sync.Mutex
	sent      []*bot.SendMessageParams
	edits     []*bot.EditMessageTextParams
	answers   []*bot.AnswerCallbackQueryParams
	links     []*bot.CreateInvoiceLinkParams
	preAnswer []*bot.AnswerPreCheckoutQueryParams
	refunds   []*bot.RefundStarPaymentParams
	subEdits  []*bot.EditUserStarSubscriptionParams
	deleted   []int
	nextID    int

	// журнал показанного пользователю в порядке вызовов (отправки и правки вместе)
	shown []shownMessage

	copies    []*bot.CopyMessageParams
	reactions []*bot.SetMessageReactionParams
	copyErr   error
	chat      models.ChatFullInfo

	editErr      error
	linkErr      error
	refundErr    error
	subEditErrs  map[string]error // по charge id
	preAnswerErr error
}

type shownMessage struct {
	Text   string
	Markup *models.InlineKeyboardMarkup
}

func (t *fakeTG) CopyMessage(_ context.Context, pr *bot.CopyMessageParams) (*models.MessageID, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.copyErr != nil {
		return nil, t.copyErr
	}
	t.copies = append(t.copies, pr)
	t.nextID++
	return &models.MessageID{ID: 100 + t.nextID}, nil
}
func (t *fakeTG) SetMessageReaction(_ context.Context, pr *bot.SetMessageReactionParams) (bool, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.reactions = append(t.reactions, pr)
	return true, nil
}
func (t *fakeTG) GetChat(context.Context, *bot.GetChatParams) (*models.ChatFullInfo, error) {
	return &t.chat, nil
}
func (t *fakeTG) SendMessage(_ context.Context, pr *bot.SendMessageParams) (*models.Message, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.sent = append(t.sent, pr)
	m, _ := pr.ReplyMarkup.(*models.InlineKeyboardMarkup)
	t.shown = append(t.shown, shownMessage{pr.Text, m})
	t.nextID++
	return &models.Message{ID: 100 + t.nextID}, nil
}
func (t *fakeTG) EditMessageText(_ context.Context, pr *bot.EditMessageTextParams) (*models.Message, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.edits = append(t.edits, pr)
	m, _ := pr.ReplyMarkup.(*models.InlineKeyboardMarkup)
	t.shown = append(t.shown, shownMessage{pr.Text, m})
	return &models.Message{ID: pr.MessageID}, t.editErr
}
func (t *fakeTG) SendPhoto(context.Context, *bot.SendPhotoParams) (*models.Message, error) {
	return nil, errors.New("hub does not send photos")
}
func (t *fakeTG) EditMessageCaption(context.Context, *bot.EditMessageCaptionParams) (*models.Message, error) {
	return nil, errors.New("hub does not edit captions")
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
	t.answers = append(t.answers, pr)
	return true, nil
}
func (t *fakeTG) CreateInvoiceLink(_ context.Context, pr *bot.CreateInvoiceLinkParams) (string, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.links = append(t.links, pr)
	if t.linkErr != nil {
		return "", t.linkErr
	}
	return "https://t.me/$invoice-link", nil
}
func (t *fakeTG) AnswerPreCheckoutQuery(ctx context.Context, pr *bot.AnswerPreCheckoutQueryParams) (bool, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.preAnswer = append(t.preAnswer, pr)
	return true, t.preAnswerErr
}
func (t *fakeTG) RefundStarPayment(_ context.Context, pr *bot.RefundStarPaymentParams) (bool, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.refunds = append(t.refunds, pr)
	return t.refundErr == nil, t.refundErr
}
func (t *fakeTG) EditUserStarSubscription(_ context.Context, pr *bot.EditUserStarSubscriptionParams) (bool, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.subEdits = append(t.subEdits, pr)
	if err := t.subEditErrs[pr.TelegramPaymentChargeID]; err != nil {
		return false, err
	}
	return true, nil
}

// lastText — текст последнего показанного пользователю сообщения (отправленного или отредактированного).
func (t *fakeTG) lastText() string {
	t.mu.Lock()
	defer t.mu.Unlock()
	if n := len(t.shown); n > 0 {
		return t.shown[n-1].Text
	}
	return ""
}

func (t *fakeTG) lastMarkup() *models.InlineKeyboardMarkup {
	t.mu.Lock()
	defer t.mu.Unlock()
	if n := len(t.shown); n > 0 {
		return t.shown[n-1].Markup
	}
	return nil
}

// buttons — все кнопки клавиатуры плоским списком.
func buttons(m *models.InlineKeyboardMarkup) []models.InlineKeyboardButton {
	var out []models.InlineKeyboardButton
	if m == nil {
		return out
	}
	for _, r := range m.InlineKeyboard {
		out = append(out, r...)
	}
	return out
}

func hasButton(m *models.InlineKeyboardMarkup, data string) bool {
	for _, b := range buttons(m) {
		if b.CallbackData == data {
			return true
		}
	}
	return false
}

func hasURLButton(m *models.InlineKeyboardMarkup, url string) bool {
	for _, b := range buttons(m) {
		if b.URL == url {
			return true
		}
	}
	return false
}

type testHub struct {
	*Hub
	api     *fakeAPI
	tg      *fakeTG
	state   *memState
	pending *memPending
}

const testUser = int64(777)

func newTestHub() *testHub {
	api := &fakeAPI{
		profile: apiclient.Profile{
			UserId: 1, Language: "ru", Timezone: "Europe/Moscow", ReferralCode: "abcdef0123",
			Settings: apiclient.Settings{DigestTime: "09:00", NotificationsEnabled: true},
		},
		ent: apiclient.Entitlements{Plan: apiclient.PlanState{Code: "free", Name: "Free"}},
	}
	tg := &fakeTG{subEditErrs: map[string]error{}}
	st, pend := &memState{}, &memPending{}
	log := slog.New(slog.NewTextHandler(io.Discard, nil))
	h := &Hub{
		api: api, tg: tg, state: st, pending: pend, live: spa.NewMemStore(), log: log,
		mw:  botmw.New(botmw.Config{API: api, BotCode: "hub", Log: log}),
		cfg: Config{Common: botrun.Common{Name: "hub"}, AdminIDs: []int64{900}},
	}
	return &testHub{Hub: h, api: api, tg: tg, state: st, pending: pend}
}

func (h *testHub) session() *botmw.Session {
	return &botmw.Session{TelegramID: testUser, ChatID: testUser, Lang: "ru", RequestID: "req-test"}
}

func (h *testHub) ctx() context.Context {
	return botmw.ContextWithSession(apiclient.WithUser(context.Background(), testUser), h.session())
}

func (h *testHub) ctxFor(s *botmw.Session) context.Context {
	return botmw.ContextWithSession(apiclient.WithUser(context.Background(), s.TelegramID), s)
}

func msgUpdate(text string, from int64) *models.Update {
	return &models.Update{Message: &models.Message{ID: 7, Text: text, From: &models.User{ID: from}, Chat: models.Chat{ID: from, Type: models.ChatTypePrivate}}}
}

func cbUpdate(data string, msgID int) *models.Update {
	return &models.Update{CallbackQuery: &models.CallbackQuery{
		ID: "cb-1", From: models.User{ID: testUser}, Data: data,
		Message: models.MaybeInaccessibleMessage{Message: &models.Message{ID: msgID, Chat: models.Chat{ID: testUser, Type: models.ChatTypePrivate}}},
	}}
}

var errNet = errors.New("network is down")

func problem(code string) error { return &apiclient.APIError{Status: 400, Code: code, Detail: code} }

func init() { _ = time.Second }

func botmwNoSession() context.Context { return context.Background() }
