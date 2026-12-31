package botmw

import (
	"context"
	"errors"
	"io"
	"log/slog"
	"strings"
	"testing"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

type fakeAPI struct {
	calls   []apiclient.BotStateRequest
	users   []int64
	reqIDs  []string
	refs    []string
	err     error
	bots    []apiclient.BotInfo
	botsErr error
	botsN   int
	lang    string
}

func (f *fakeAPI) BotState(ctx context.Context, req apiclient.BotStateRequest) (*apiclient.BotState, error) {
	f.calls = append(f.calls, req)
	id, _ := apiclient.UserFrom(ctx)
	f.users = append(f.users, id)
	f.reqIDs = append(f.reqIDs, apiclient.RequestIDFrom(ctx))
	f.refs = append(f.refs, apiclient.ReferralFrom(ctx))
	if f.err != nil {
		return nil, f.err
	}
	return &apiclient.BotState{BotCode: "diary", Status: "active", Language: f.lang}, nil
}

func (f *fakeAPI) Bots(context.Context) ([]apiclient.BotInfo, error) {
	f.botsN++
	return f.bots, f.botsErr
}

func newMW(api *fakeAPI) *Middleware {
	return New(Config{API: api, BotCode: "diary", Log: slog.New(slog.NewTextHandler(io.Discard, nil))})
}

func private(id int64) models.Chat { return models.Chat{ID: id, Type: models.ChatTypePrivate} }

func message(userID int64, text string) *models.Update {
	return &models.Update{ID: 100, Message: &models.Message{
		Text: text, From: &models.User{ID: userID, Username: "anna", FirstName: "Анна", LastName: "Ли", LanguageCode: "en-US"}, Chat: private(userID),
	}}
}

// run прогоняет апдейт через middleware и возвращает сессию, которую увидел следующий обработчик (nil, если не вызван).
func run(mw *Middleware, u *models.Update) (sess *Session, called bool) {
	h := mw.Wrap(func(ctx context.Context, _ *bot.Bot, _ *models.Update) {
		called = true
		sess = SessionFrom(ctx)
	})
	h(context.Background(), nil, u)
	return sess, called
}

func TestEveryMessageTouchesTheUserAndPassesRequestIDAndUser(t *testing.T) {
	api := &fakeAPI{}
	sess, called := run(newMW(api), message(777, "привет"))
	if !called || sess == nil {
		t.Fatal("обработчик не вызван или нет сессии")
	}
	if len(api.calls) != 1 || api.calls[0].Event != apiclient.BotEventSeen {
		t.Fatalf("ожидался один seen: %+v", api.calls)
	}
	if api.users[0] != 777 || !strings.HasPrefix(api.reqIDs[0], "u100-") {
		t.Errorf("user=%d request_id=%q", api.users[0], api.reqIDs[0])
	}
	if api.calls[0].ChatId == nil || *api.calls[0].ChatId != 777 || *api.calls[0].Username != "anna" {
		t.Errorf("chat/username: %+v", api.calls[0])
	}
	if api.calls[0].DisplayName == nil || *api.calls[0].DisplayName != "Анна Ли" {
		t.Errorf("имя из Telegram должно уходить в API: %+v", api.calls[0].DisplayName)
	}
	if sess.IsStart || sess.State == nil || sess.RequestID != api.reqIDs[0] {
		t.Errorf("сессия: %+v", sess)
	}
}

// Язык Telegram у человека английский (message), но бот говорит на языке профиля: сам язык не переключается.
func TestTheLanguageComesFromTheProfileAndNotFromTelegram(t *testing.T) {
	for profile, want := range map[string]string{"en": "en", "ru": "ru", "": "ru", "xx": "ru"} {
		if sess, _ := run(newMW(&fakeAPI{lang: profile}), message(1, "hi")); sess.Lang != want {
			t.Errorf("профиль %q: %q, нужен %q", profile, sess.Lang, want)
		}
	}
	if sess, _ := run(newMW(&fakeAPI{lang: "en", err: errors.New("down")}), message(1, "hi")); sess.Lang != "ru" {
		t.Errorf("API не ответил: %q", sess.Lang)
	}
}

func TestEnglishTextsAreComplete(t *testing.T) {
	if gaps := i18n.Gaps("en"); len(gaps) != 0 {
		t.Errorf("английские тексты: %v", gaps)
	}
	if FeatureName("en", "diary.import") != "list import" || FeatureName("ru", "some.key") != "some.key" {
		t.Error("названия функций тарифа")
	}
}

func TestStartParsesDeepLinkAndPassesReferralOnTheFirstCall(t *testing.T) {
	api := &fakeAPI{}
	sess, _ := run(newMW(api), message(5, "/start ref_0123456789-from_subs-plan_pro"))
	if api.calls[0].Event != apiclient.BotEventStart {
		t.Fatalf("event = %s", api.calls[0].Event)
	}
	if api.refs[0] != "0123456789" {
		t.Errorf("реферальный код должен уйти в самом первом вызове: %q", api.refs[0])
	}
	if !sess.IsStart || sess.Start.Ref != "0123456789" || sess.Start.From != "subs" || sess.Start.Plan != "pro" {
		t.Errorf("start = %+v", sess.Start)
	}

	// /start без payload и с мусором: реферала нет
	api = &fakeAPI{}
	run(newMW(api), message(5, "/start"))
	run(newMW(api), message(5, "/start ref_nothex"))
	if api.refs[0] != "" || api.refs[1] != "" {
		t.Errorf("refs = %v", api.refs)
	}
}

func chatMember(userID int64, chat models.Chat, status models.ChatMemberType) *models.Update {
	cm := models.ChatMember{Type: status}
	switch status {
	case models.ChatMemberTypeBanned:
		cm.Banned = &models.ChatMemberBanned{}
	case models.ChatMemberTypeLeft:
		cm.Left = &models.ChatMemberLeft{}
	case models.ChatMemberTypeMember:
		cm.Member = &models.ChatMemberMember{}
	}
	return &models.Update{ID: 9, MyChatMember: &models.ChatMemberUpdated{From: models.User{ID: userID}, Chat: chat, NewChatMember: cm}}
}

func TestMyChatMemberMapsToBlockAndUnblockAndStopsThere(t *testing.T) {
	for status, want := range map[models.ChatMemberType]apiclient.BotEvent{
		models.ChatMemberTypeBanned: apiclient.BotEventBlocked,
		models.ChatMemberTypeMember: apiclient.BotEventUnblocked,
		models.ChatMemberTypeLeft:   apiclient.BotEventLeft,
	} {
		api := &fakeAPI{}
		_, called := run(newMW(api), chatMember(8, private(8), status))
		if called {
			t.Errorf("%s: обработчики не должны вызываться для my_chat_member", status)
		}
		if len(api.calls) != 1 || api.calls[0].Event != want {
			t.Errorf("%s: calls = %+v, want %s", status, api.calls, want)
		}
	}
	// группы хаб не отслеживает: API не вызывается, апдейт идёт дальше
	api := &fakeAPI{}
	_, called := run(newMW(api), chatMember(8, models.Chat{ID: -100, Type: models.ChatTypeGroup}, models.ChatMemberTypeMember))
	if len(api.calls) != 0 || !called {
		t.Errorf("группа: calls=%v called=%v", api.calls, called)
	}
}

func TestCallbackQueryAndSubscriptionUpdatesAreAttributedToTheUser(t *testing.T) {
	api := &fakeAPI{}
	cb := &models.Update{ID: 1, CallbackQuery: &models.CallbackQuery{From: models.User{ID: 31}, Data: "m:menu"}}
	sess, called := run(newMW(api), cb)
	if !called || sess.TelegramID != 31 || api.users[0] != 31 {
		t.Errorf("callback: %+v %v", sess, api.users)
	}
	sub := &models.Update{ID: 2, Subscription: &models.BotSubscriptionUpdated{User: models.User{ID: 32}, State: models.BotSubscriptionStateCanceled}}
	sess, _ = run(newMW(api), sub)
	if sess.TelegramID != 32 {
		t.Errorf("subscription: %+v", sess)
	}
}

func TestBotsAndUpdatesWithoutUsersAreNotTracked(t *testing.T) {
	api := &fakeAPI{}
	bot := &models.Update{Message: &models.Message{Text: "x", From: &models.User{ID: 1, IsBot: true}, Chat: private(1)}}
	channel := &models.Update{ChannelPost: &models.Message{Text: "post", Chat: models.Chat{ID: -1, Type: models.ChatTypeChannel}}}
	for _, u := range []*models.Update{bot, channel} {
		if _, called := run(newMW(api), u); !called {
			t.Error("апдейт должен дойти до обработчика")
		}
	}
	if len(api.calls) != 0 {
		t.Errorf("API не должен вызываться: %v", api.calls)
	}
}

func TestAPIFailureDoesNotDropTheUpdate(t *testing.T) {
	api := &fakeAPI{err: errors.New("api is down")}
	sess, called := run(newMW(api), message(5, "/start"))
	if !called || sess == nil || sess.State != nil {
		t.Fatalf("called=%v sess=%+v", called, sess)
	}
}

func TestHubLinkIsBuiltFromTheRegistryAndCached(t *testing.T) {
	url := "https://t.me/anime_hub_bot"
	api := &fakeAPI{bots: []apiclient.BotInfo{{Code: "diary"}, {Code: "hub", Url: &url}}}
	mw := newMW(api)
	ctx := context.Background()

	if got := mw.HubLink(ctx, StartParams{From: "diary", Plan: "pro"}); got != url+"?start=from_diary-plan_pro" {
		t.Errorf("link = %q", got)
	}
	if got := mw.HubLink(ctx, StartParams{}); got != url {
		t.Errorf("link without context = %q", got)
	}
	if got := mw.AppLink(ctx, "home"); got != "" {
		t.Errorf("миниапп не включён, а ссылка есть: %q", got)
	}
	app := url + "?startapp"
	if got := newMW(&fakeAPI{bots: []apiclient.BotInfo{{Code: "hub", Url: &url, AppUrl: &app}}}).AppLink(ctx, "anime-5"); got != app+"=anime-5_bot-diary" {
		t.Errorf("app link = %q", got)
	}
	if got := newMW(&fakeAPI{bots: []apiclient.BotInfo{{Code: "hub", Url: &url, AppUrl: &app}}}).AppLink(ctx, "anime-5", "d17"); got != app+"=anime-5_bot-diary_d17" {
		t.Errorf("app link with extra = %q", got)
	}
	if api.botsN != 1 {
		t.Errorf("реестр должен запрашиваться один раз, запросов: %d", api.botsN)
	}

	// хаб ещё не зарегистрировался: ссылки нет, кнопка не строится, пустой ответ недолго помнится
	empty := &fakeAPI{bots: []apiclient.BotInfo{{Code: "hub"}}}
	mw = newMW(empty)
	if mw.HubURL(ctx) != "" || mw.BuyProKeyboard(ctx, "ru") != nil {
		t.Error("без username хаба ссылки быть не должно")
	}
	mw.HubURL(ctx)
	if empty.botsN != 1 {
		t.Errorf("пустой результат не должен дёргать реестр на каждый вызов: %d", empty.botsN)
	}
}

func TestAPersonalBotStaysSilentInGroups(t *testing.T) {
	group := models.Chat{ID: -100, Type: models.ChatTypeSupergroup}
	from := &models.User{ID: 8, FirstName: "Друг"}
	text := &models.Update{Message: &models.Message{Text: "шо", From: from, Chat: group}}
	start := &models.Update{Message: &models.Message{Text: "/start", From: from, Chat: group}}
	press := &models.Update{CallbackQuery: &models.CallbackQuery{From: *from, Message: models.MaybeInaccessibleMessage{
		Type: models.MaybeInaccessibleMessageTypeMessage, Message: &models.Message{Chat: group}}}}
	stale := &models.Update{CallbackQuery: &models.CallbackQuery{From: *from, Message: models.MaybeInaccessibleMessage{
		Type: models.MaybeInaccessibleMessageTypeInaccessibleMessage, InaccessibleMessage: &models.InaccessibleMessage{Chat: group}}}}
	for name, u := range map[string]*models.Update{"текст": text, "команда": start, "кнопка": press, "старая кнопка": stale} {
		api := &fakeAPI{}
		if _, called := run(newMW(api), u); called || len(api.calls) != 0 {
			t.Errorf("%s: бот ответил в группе (called=%v, calls=%d)", name, called, len(api.calls))
		}
		// бот чата модерации в группе работает
		moderation := New(Config{API: &fakeAPI{}, BotCode: "moderation", Groups: true})
		if _, called := run(moderation, u); !called {
			t.Errorf("%s: бот модерации не получил апдейт", name)
		}
	}
	paid := &models.Update{Message: &models.Message{From: from, Chat: group, SuccessfulPayment: &models.SuccessfulPayment{}}}
	if _, called := run(newMW(&fakeAPI{}), paid); !called {
		t.Error("оплата потерялась")
	}
}
