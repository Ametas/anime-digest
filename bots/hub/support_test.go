package main

import (
	"context"
	"errors"
	"fmt"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
)

const supportChat = int64(-1009600000001)

func supportHub() *testHub {
	h := newTestHub()
	h.cfg.SupportChatID = supportChat
	h.tg.chat.IsForum = true
	h.api.thread.Person = apiclient.SupportPerson{Since: time.Date(2026, 12, 12, 10, 0, 0, 0, time.UTC), PlanName: "Free", Anime: 120, Manga: 4}
	return h
}

func person(id int, text string) *models.Update {
	u := msgUpdate(text, testUser)
	u.Message.ID = id
	u.Message.From.FirstName, u.Message.From.Username = "Мика <3", "mika"
	return u
}

// toTopic — что бот сам написал в группе команды.
func (h *testHub) toTopic() []*bot.SendMessageParams {
	var out []*bot.SendMessageParams
	for _, m := range h.tg.sent {
		if m.ChatID == any(supportChat) {
			out = append(out, m)
		}
	}
	return out
}

func TestTheFirstQuestionOpensATopicWithACardAndTheNextOnesJoinIt(t *testing.T) {
	h := supportHub()
	h.dispatch(h.ctx(), msgUpdate("/support", testUser))
	if !strings.Contains(h.tg.lastText(), "Напишите сюда") {
		t.Fatalf("приглашение: %q", h.tg.lastText())
	}
	h.dispatch(h.ctx(), person(31, "Не приходят уведомления"))

	if want := []string{"create Мика <3 · @mika", "pin"}; !slices.Equal(h.tg.topicLog, want) {
		t.Fatalf("топик: %v", h.tg.topicLog)
	}
	card := h.toTopic()
	if len(card) != 1 || card[0].MessageThreadID != 5 {
		t.Fatalf("карточка: %+v", card)
	}
	for _, part := range []string{"<b>Мика &lt;3</b>", "@mika · id <code>777</code>", "с 12.12.2026, тариф Free", "аниме 120, манга 4"} {
		if !strings.Contains(card[0].Text, part) {
			t.Errorf("в карточке нет %q: %q", part, card[0].Text)
		}
	}
	keys := card[0].ReplyMarkup.(*models.InlineKeyboardMarkup).InlineKeyboard[0]
	if keys[0].CallbackData != "supt:closed:5" || keys[1].CallbackData != "supt:spam:5" {
		t.Errorf("кнопки карточки: %+v", keys)
	}
	if len(h.tg.copies) != 1 || h.tg.copies[0].MessageID != 31 || h.tg.copies[0].MessageThreadID != 5 {
		t.Fatalf("сообщение копируется в топик: %+v", h.tg.copies)
	}
	if !strings.Contains(h.tg.lastText(), "Сообщение у поддержки") || slices.Contains(h.tg.deleted, 31) {
		t.Errorf("подтверждение %q, вопрос остаётся в чате: %v", h.tg.lastText(), h.tg.deleted)
	}

	first := 100 + h.tg.nextID // «Доставлено» под первым сообщением
	photo := person(32, "")
	photo.Message.Photo = []models.PhotoSize{{FileID: "f"}}
	h.dispatch(h.ctx(), photo)
	if len(h.tg.copies) != 2 || h.tg.copies[1].MessageThreadID != 5 || len(h.toTopic()) != 1 {
		t.Errorf("второе сообщение идёт в тот же топик: %+v", h.tg.copies)
	}
	if !strings.Contains(h.tg.lastText(), "Добавили к вашему вопросу") || !slices.Contains(h.tg.deleted, first) || len(h.tg.reactions) != 0 {
		t.Errorf("сообщение бота снова последнее, прежнее удалено, реакций нет: %q %v", h.tg.lastText(), h.tg.deleted)
	}
	if h.api.posts[1][1] != 32 || len(h.api.topics) != 1 {
		t.Errorf("связь копии и сообщения: %v, топики %v", h.api.posts, h.api.topics)
	}
}

func TestAReturningPersonGetsTheirTopicReopened(t *testing.T) {
	h := supportHub()
	h.api.thread.TopicId = p(int64(9))
	_ = h.state.Set(h.ctx(), testUser, stateSupport, supportTTL)
	h.dispatch(h.ctx(), person(33, "снова я"))
	if !slices.Equal(h.tg.topicLog, []string{"open 9"}) || h.tg.copies[0].MessageThreadID != 9 || len(h.toTopic()) != 0 {
		t.Errorf("прежний топик открывается, второй карточки нет: %v", h.tg.topicLog)
	}
}

func TestADeletedTopicIsReplaced(t *testing.T) {
	h := supportHub()
	h.api.thread = apiclient.SupportThread{State: apiclient.SupportStateContinued, TopicId: p(int64(9))}
	h.tg.copyErrs = []error{errors.New("Bad Request: message thread not found")}
	_ = h.state.Set(h.ctx(), testUser, stateSupport, supportTTL)
	h.dispatch(h.ctx(), person(34, "ау"))
	if len(h.api.topics) != 1 || len(h.tg.copies) != 1 || h.tg.copies[0].MessageThreadID != int(h.api.topics[0]) {
		t.Errorf("сообщение уходит в новый топик: %v %+v", h.api.topics, h.tg.copies)
	}
}

func TestATextOutOfTheBlueIsOfferedToSupportAndNotLost(t *testing.T) {
	h := supportHub()
	h.dispatch(h.ctx(), person(40, "у меня пропал дневник"))
	if len(h.tg.copies) != 0 || slices.Contains(h.tg.deleted, 40) {
		t.Fatalf("без согласия не отправляем и не удаляем: %+v %v", h.tg.copies, h.tg.deleted)
	}
	h.dispatch(h.ctx(), cbUpdate("sup:40", 101))
	if len(h.tg.copies) != 1 || h.tg.copies[0].MessageID != 40 || h.tg.copies[0].FromChatID != any(testUser) {
		t.Errorf("по кнопке уходит это же сообщение: %+v", h.tg.copies)
	}
}

func TestATimezoneTypedByHandIsNotMistakenForAQuestion(t *testing.T) {
	h := supportHub()
	_ = h.state.Set(h.ctx(), testUser, stateAwaitTZ, stateTTL)
	h.dispatch(h.ctx(), person(41, "Europe/Berlin"))
	if len(h.api.patched) != 1 || h.api.called("SupportMessage") != 0 {
		t.Errorf("пояс: %+v", h.api.patched)
	}
}

func TestPaySupportAndTheSiteLinkOpenTheSameConversation(t *testing.T) {
	h := supportHub()
	h.dispatch(h.ctx(), msgUpdate("/paysupport", testUser))
	if !strings.Contains(h.tg.lastText(), "ID платежа") {
		t.Errorf("/paysupport: %q", h.tg.lastText())
	}
	h.dispatch(h.ctx(), person(50, "верните звёзды"))
	h.dispatch(h.ctx(), person(51, "вот чек"))
	if team := h.toTopic(); len(team) != 2 || !strings.Contains(team[1].Text, "Вопрос об оплате") {
		t.Errorf("тема видна команде один раз: %+v", team)
	}

	h = supportHub()
	s := h.session()
	s.Start = botmw.ParsePayload("support")
	h.dispatch(h.ctxFor(s), msgUpdate("/start support", testUser))
	if st, _ := h.state.Get(h.ctx(), testUser); st != stateSupport {
		t.Errorf("ссылка с сайта открывает ввод вопроса: %q", st)
	}
}

func TestFailuresAreToldAndTheConversationGoesOn(t *testing.T) {
	h := supportHub()
	_ = h.state.Set(h.ctx(), testUser, stateSupport, supportTTL)
	h.api.threadErr = problem("rate_limited")
	h.dispatch(h.ctx(), person(60, "раз"))
	if !strings.Contains(h.tg.lastText(), "Слишком много") {
		t.Errorf("лимит: %q", h.tg.lastText())
	}
	h.api.threadErr = nil
	h.tg.copyErr = errNet
	h.dispatch(h.ctx(), person(61, "два"))
	if !strings.Contains(h.tg.lastText(), "сломалось у нас") {
		t.Errorf("сбой: %q", h.tg.lastText())
	}
	h.tg.copyErr = nil
	h.dispatch(h.ctx(), person(61, "два"))
	if len(h.tg.copies) != 1 || len(h.api.topics) != 1 {
		t.Errorf("после сбоя сообщение можно отправить снова, топик тот же: %v", h.api.topics)
	}
}

func TestASpammerReachesNobody(t *testing.T) {
	h := supportHub()
	h.api.thread = apiclient.SupportThread{State: apiclient.SupportStateSpam, TopicId: p(int64(9))}
	_ = h.state.Set(h.ctx(), testUser, stateSupport, supportTTL)
	h.dispatch(h.ctx(), person(65, "купите"))
	if len(h.tg.copies)+len(h.tg.topicLog)+len(h.toTopic()) != 0 || !strings.Contains(h.tg.lastText(), "больше не принимает") {
		t.Errorf("команде не пришло ничего, человеку сказано: %q", h.tg.lastText())
	}
}

func TestSupportIsHiddenWhenThereIsNoSuitableGroup(t *testing.T) {
	public, flat := supportHub(), supportHub()
	public.tg.chat.Username = "everyone_reads"
	flat.tg.chat.IsForum = false
	public.checkSupportChat(context.Background())
	flat.checkSupportChat(context.Background())
	for name, h := range map[string]*testHub{"группы нет": newTestHub(), "группа открытая": public, "в группе нет топиков": flat} {
		if slices.Contains(dataOf(h.menu(h.ctx(), "ru", "")), "sup") {
			t.Errorf("%s: кнопки быть не должно", name)
		}
		h.dispatch(h.ctx(), person(80, "привет"))
		if len(h.tg.copies) != 0 || !strings.Contains(h.tg.lastText(), "Не понял") {
			t.Errorf("%s: %q", name, h.tg.lastText())
		}
	}
	good := supportHub()
	good.checkSupportChat(context.Background())
	if !slices.Contains(dataOf(good.menu(good.ctx(), "ru", "")), "sup") {
		t.Error("поддержка настроена: кнопка нужна")
	}
}

// ---------- группа команды ----------

// team — сообщение команды: topic = 0 — общий топик, reply = 0 — не реплай.
func team(topic, reply int, text string) *models.Update {
	m := &models.Message{ID: 70, Text: text, From: &models.User{ID: 900}, Chat: models.Chat{ID: supportChat, Type: models.ChatTypeSupergroup}}
	m.MessageThreadID, m.IsTopicMessage = topic, topic != 0
	if reply != 0 {
		m.ReplyToMessage = &models.Message{ID: reply}
	}
	return &models.Update{Message: m}
}

func TestTheTeamAnswersInTheTopicOrByReplyFromTheCommonChat(t *testing.T) {
	h := supportHub()
	h.api.recipient = &apiclient.SupportRecipient{TelegramId: testUser, UserMessageId: p(int64(31)), Language: "ru"}
	h.dispatch(botmwNoSession(), team(5, 0, "Смотрим"))
	h.dispatch(botmwNoSession(), team(5, 102, "Починили"))
	h.dispatch(botmwNoSession(), team(0, 102, "Починили"))

	if want := [][2]int64{{5, 0}, {5, 102}, {0, 102}}; !slices.Equal(h.api.asked, want) || len(h.tg.sent) != 3 {
		t.Fatalf("ответы: %v, отправлено %d", h.api.asked, len(h.tg.sent))
	}
	c := h.tg.sent[1]
	if c.ChatID != any(testUser) || c.Text != "💬 Ответ поддержки\n\nПочинили" || c.ReplyParameters.MessageID != 31 || c.ReplyMarkup == nil {
		t.Errorf("ответ приходит цитатой и с кнопкой: %+v", c)
	}
	if len(h.tg.reactions) != 3 || h.tg.reactions[0].ChatID != any(supportChat) {
		t.Error("команда видит, что ответ дошёл")
	}
	// человек просто пишет в ответ, кнопка не нужна
	h.dispatch(h.ctx(), person(33, "спасибо"))
	if len(h.tg.copies) != 1 || h.tg.copies[0].ChatID != any(supportChat) {
		t.Errorf("продолжение разговора: %+v", h.tg.copies)
	}
}

// Ответ подписан, а его оформление остаётся на своих местах: смещения Telegram считает в UTF-16, эмодзи заголовка занимает две единицы.
func TestAnAnswerIsSignedWhateverItIs(t *testing.T) {
	h := supportHub()
	h.api.recipient = &apiclient.SupportRecipient{TelegramId: testUser, Language: "ru"}
	bold := team(5, 0, "Уже починили")
	bold.Message.Entities = []models.MessageEntity{{Type: models.MessageEntityTypeBold, Offset: 4, Length: 8}}
	h.dispatch(botmwNoSession(), bold)
	if e := h.tg.sent[0].Entities; len(e) != 2 || e[0].Length != 18 || e[1].Offset != 24 {
		t.Errorf("оформление: %+v", e)
	}

	photo := team(5, 0, "")
	photo.Message.Photo, photo.Message.Caption = []models.PhotoSize{{FileID: "f"}}, "вот здесь"
	h.dispatch(botmwNoSession(), photo)
	if c := h.tg.copies[0]; c.Caption != "💬 Ответ поддержки\n\nвот здесь" || c.ReplyMarkup == nil || len(h.tg.sent) != 1 {
		t.Errorf("фото: %+v", c)
	}

	for _, long := range []*models.Update{team(5, 0, strings.Repeat("я", 4090)), team(5, 0, "")} {
		if long.Message.Text == "" {
			long.Message.Sticker = &models.Sticker{}
		}
		sent, copies := len(h.tg.sent), len(h.tg.copies)
		h.dispatch(botmwNoSession(), long)
		if len(h.tg.sent) != sent+1 || h.tg.sent[sent].Text != "💬 Ответ поддержки" || len(h.tg.copies) != copies+1 {
			t.Errorf("заголовок отдельно: %+v", h.tg.sent[sent:])
		}
	}
}

func TestNotesAndTheCommonTopicStayWithTheTeam(t *testing.T) {
	h := supportHub()
	h.api.recipient = &apiclient.SupportRecipient{TelegramId: testUser, Language: "ru"}
	service := team(5, 0, "")
	service.Message.PinnedMessage = &models.MaybeInaccessibleMessage{}
	for _, u := range []*models.Update{team(5, 0, "// он уже писал в мае"), team(5, 0, "/start"), team(0, 0, "всем привет"), service} {
		h.dispatch(botmwNoSession(), u)
	}
	h.api.recipient = nil // топик не человека
	h.dispatch(botmwNoSession(), team(8, 0, "планёрка"))
	if len(h.tg.copies)+len(h.tg.sent) != 0 {
		t.Errorf("это никому не уходит: %+v %+v", h.tg.copies, h.tg.sent)
	}
}

func TestTheTeamLearnsThatAnAnswerWasNotDelivered(t *testing.T) {
	h := supportHub()
	h.api.recipient = &apiclient.SupportRecipient{TelegramId: testUser, Language: "ru"}
	h.tg.userErr = fmt.Errorf("%w, blocked", bot.ErrorForbidden)
	h.dispatch(botmwNoSession(), team(5, 0, "Починили"))
	if len(h.tg.sent) != 1 || !strings.Contains(h.tg.sent[0].Text, "заблокировал") || h.tg.sent[0].MessageThreadID != 5 {
		t.Errorf("сообщение команде: %+v", h.tg.sent)
	}
}

func press(chat int64, data string) *models.Update {
	return &models.Update{CallbackQuery: &models.CallbackQuery{ID: "c", From: models.User{ID: testUser}, Data: data,
		Message: models.MaybeInaccessibleMessage{Message: &models.Message{ID: 101, Chat: models.Chat{ID: chat}}}}}
}

func TestCardButtonsCloseSilenceAndBringBack(t *testing.T) {
	h := supportHub()
	h.dispatch(h.ctx(), press(testUser, "supt:spam:5"))
	h.dispatch(botmwNoSession(), press(supportChat, "supt:nonsense:5"))
	if len(h.api.statuses) != 0 {
		t.Fatalf("из лички и с чужими данными кнопка не действует: %v", h.api.statuses)
	}
	for _, status := range []string{"closed", "spam", "open"} {
		h.dispatch(botmwNoSession(), press(supportChat, "supt:"+status+":5"))
	}
	if want := []string{"5:closed", "5:spam", "5:open"}; !slices.Equal(h.api.statuses, want) {
		t.Errorf("решения: %v", h.api.statuses)
	}
	if want := []string{"close 5", "keys ↩️ Не спам", "close 5", "open 5", "keys ✅ Закрыть"}; !slices.Equal(h.tg.topicLog, want) {
		t.Errorf("топик: %v", h.tg.topicLog)
	}
	// закрыли средствами Telegram
	native := team(5, 0, "")
	native.Message.ForumTopicClosed = &models.ForumTopicClosed{}
	h.dispatch(botmwNoSession(), native)
	if h.api.statuses[3] != "5:closed" {
		t.Errorf("закрытие без кнопки: %v", h.api.statuses)
	}
}

// Через настоящий клиент и middleware: сообщения команды и нажатия в группе не заводят пользователей хаба.
func TestWiredTeamMessagesReachTheHubWithoutTouchingUsers(t *testing.T) {
	_, h, api, tgs, _ := wired(t)
	h.cfg.SupportChatID = supportChat
	h.mw = botmw.New(botmw.Config{API: api, BotCode: "hub", Log: h.log, ServiceChat: supportChat})
	b, err := bot.New("123:TEST", h.options(bot.WithServerURL(tgs.srv.URL), bot.WithNotAsyncHandlers())...)
	if err != nil {
		t.Fatal(err)
	}
	h.tg = b
	for i, u := range []*models.Update{team(5, 0, "ответ"), press(supportChat, "supt:closed:5")} {
		u.ID = int64(i + 1)
		b.ProcessUpdate(context.Background(), u)
	}
	if api.called("BotState") != 0 || api.called("SupportRecipient") != 1 || api.called("SupportPutStatus") != 1 {
		t.Errorf("вызовы: %v", api.calls)
	}
}
