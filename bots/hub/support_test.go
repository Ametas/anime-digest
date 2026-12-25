package main

import (
	"context"
	"fmt"
	"slices"
	"strings"
	"testing"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
)

const supportChat = int64(-1009600000001)

func supportHub() *testHub {
	h := newTestHub()
	h.cfg.SupportChatID = supportChat
	return h
}

func person(id int, text string) *models.Update {
	u := msgUpdate(text, testUser)
	u.Message.ID = id
	u.Message.From.FirstName, u.Message.From.Username = "Мика", "mika"
	return u
}

// answer — ответ команды в канале на пост replyTo.
func answer(replyTo int) *models.Update {
	return &models.Update{ChannelPost: &models.Message{ID: 70, Text: "Починили", Chat: models.Chat{ID: supportChat, Type: models.ChatTypeChannel}, ReplyToMessage: &models.Message{ID: replyTo}}}
}

func TestAQuestionBecomesATicketAndTheNextMessagesJoinIt(t *testing.T) {
	h := supportHub()
	h.dispatch(h.ctx(), msgUpdate("/support", testUser))
	if !strings.Contains(h.tg.lastText(), "Напишите сюда") {
		t.Fatalf("приглашение: %q", h.tg.lastText())
	}
	h.dispatch(h.ctx(), person(31, "Не приходят уведомления"))

	var head *bot.SendMessageParams
	for _, m := range h.tg.sent {
		if m.ChatID == any(supportChat) {
			head = m
		}
	}
	if head == nil || !strings.Contains(head.Text, "№12") || !strings.Contains(head.Text, "Мика, @mika, id 777") {
		t.Fatalf("шапка обращения: %+v", head)
	}
	if len(h.tg.copies) != 1 || h.tg.copies[0].MessageID != 31 || h.tg.copies[0].ReplyParameters.MessageID != int(h.api.supportHead) {
		t.Fatalf("сообщение копируется под шапку: %+v", h.tg.copies)
	}
	if !strings.Contains(h.tg.lastText(), "№12 отправлено") {
		t.Errorf("подтверждение: %q", h.tg.lastText())
	}
	if slices.Contains(h.tg.deleted, 31) {
		t.Error("вопрос человека остаётся в чате")
	}

	sent := len(h.tg.sent)
	photo := person(32, "")
	photo.Message.Photo = []models.PhotoSize{{FileID: "f"}}
	h.dispatch(h.ctx(), photo)
	if len(h.tg.copies) != 2 || len(h.tg.sent) != sent || len(h.tg.reactions) != 1 || h.tg.reactions[0].MessageID != 32 {
		t.Errorf("второе сообщение добавляется молча, с реакцией: copies=%d sent=%d", len(h.tg.copies), len(h.tg.sent)-sent)
	}
	if want := [3]int64{12, h.api.supportPosts[2][1], 32}; h.api.supportPosts[2] != want {
		t.Errorf("связь поста и сообщения: %v", h.api.supportPosts)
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
	if len(h.api.patched) != 1 || h.api.called("SupportOpen") != 0 {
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
	if h.api.supportTopics[0] != apiclient.Payment {
		t.Errorf("тема: %v", h.api.supportTopics)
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
	h.api.supportErr = problem("rate_limited")
	h.dispatch(h.ctx(), person(60, "раз"))
	if !strings.Contains(h.tg.lastText(), "Слишком много") {
		t.Errorf("лимит: %q", h.tg.lastText())
	}
	h.api.supportErr = nil
	h.tg.copyErr = errNet
	h.dispatch(h.ctx(), person(61, "два"))
	if !strings.Contains(h.tg.lastText(), "Не получилось отправить") {
		t.Errorf("сбой: %q", h.tg.lastText())
	}
	h.tg.copyErr = nil
	h.dispatch(h.ctx(), person(61, "два"))
	if len(h.tg.copies) != 1 {
		t.Error("после сбоя сообщение можно отправить снова")
	}
}

func TestAnAnswerInTheChannelReachesThePersonAndOpensTheDialog(t *testing.T) {
	h := supportHub()
	h.api.recipient = &apiclient.SupportRecipient{TicketId: 12, TelegramId: testUser, UserMessageId: p(int64(31)), Language: "ru"}
	h.dispatch(botmwNoSession(), answer(102))

	if len(h.tg.copies) != 1 {
		t.Fatalf("ответ не ушёл: %+v", h.tg.copies)
	}
	c := h.tg.copies[0]
	if c.ChatID != any(testUser) || c.MessageID != 70 || c.ReplyParameters.MessageID != 31 || c.ReplyMarkup == nil {
		t.Errorf("ответ на сообщение человека с кнопкой: %+v", c)
	}
	if len(h.tg.reactions) != 1 || h.tg.reactions[0].ChatID != any(supportChat) {
		t.Error("команда видит, что ответ дошёл")
	}
	// человек просто пишет в ответ, кнопка не нужна
	h.dispatch(h.ctx(), person(33, "спасибо"))
	if len(h.tg.copies) != 2 || h.tg.copies[1].ChatID != any(supportChat) {
		t.Errorf("продолжение разговора: %+v", h.tg.copies)
	}
}

func TestTeamNotesStayInTheChannel(t *testing.T) {
	h := supportHub()
	h.dispatch(botmwNoSession(), answer(5)) // ответ на пост не из обращений
	note := answer(0)
	note.ChannelPost.ReplyToMessage = nil
	h.dispatch(botmwNoSession(), note)
	if len(h.tg.copies)+len(h.tg.sent) != 0 {
		t.Errorf("заметки команды никому не уходят: %+v %+v", h.tg.copies, h.tg.sent)
	}
}

func TestTheTeamLearnsThatAnAnswerWasNotDelivered(t *testing.T) {
	h := supportHub()
	h.api.recipient = &apiclient.SupportRecipient{TelegramId: testUser, Language: "ru"}
	h.tg.copyErr = fmt.Errorf("%w, blocked", bot.ErrorForbidden)
	h.dispatch(botmwNoSession(), answer(102))
	if len(h.tg.sent) != 1 || !strings.Contains(h.tg.sent[0].Text, "заблокировал") || h.tg.sent[0].ReplyParameters.MessageID != 70 {
		t.Errorf("сообщение команде: %+v", h.tg.sent)
	}
}

func closePress(chat int64) *models.Update {
	return &models.Update{CallbackQuery: &models.CallbackQuery{ID: "c", From: models.User{ID: testUser}, Data: "supc:12",
		Message: models.MaybeInaccessibleMessage{Message: &models.Message{ID: 101, Text: "🆕 Обращение №12", Chat: models.Chat{ID: chat}}}}}
}

func TestOnlyTheChannelCanCloseATicket(t *testing.T) {
	h := supportHub()
	h.dispatch(h.ctx(), closePress(testUser))
	if len(h.api.closed) != 0 {
		t.Fatal("из лички обращение закрыть нельзя")
	}
	h.dispatch(botmwNoSession(), closePress(supportChat))
	if len(h.api.closed) != 1 || !strings.Contains(h.tg.edits[0].Text, "Закрыто") || h.tg.edits[0].ReplyMarkup != nil {
		t.Errorf("закрытие: %v %+v", h.api.closed, h.tg.edits)
	}
}

func TestSupportIsHiddenWhenThereIsNoChannelOrItIsPublic(t *testing.T) {
	open := supportHub()
	open.tg.chat.Username = "everyone_reads"
	open.checkSupportChat(context.Background())
	for name, h := range map[string]*testHub{"канала нет": newTestHub(), "канал открытый": open} {
		if slices.Contains(dataOf(h.menu(h.ctx(), "ru", "")), "sup") {
			t.Errorf("%s: кнопки быть не должно", name)
		}
		h.dispatch(h.ctx(), person(80, "привет"))
		if len(h.tg.copies) != 0 || !strings.Contains(h.tg.lastText(), "Не понял") {
			t.Errorf("%s: %q", name, h.tg.lastText())
		}
	}
	if h := supportHub(); !slices.Contains(dataOf(h.menu(h.ctx(), "ru", "")), "sup") {
		t.Error("поддержка настроена: кнопка нужна")
	}
}

// Через настоящий клиент и middleware: пост канала и нажатие в нём не заводят пользователя.
func TestWiredChannelPostsReachTheHubWithoutTouchingUsers(t *testing.T) {
	_, h, api, tgs, _ := wired(t)
	h.cfg.SupportChatID = supportChat
	h.mw = botmw.New(botmw.Config{API: api, BotCode: "hub", Log: h.log, ServiceChat: supportChat})
	b, err := bot.New("123:TEST", h.options(bot.WithServerURL(tgs.srv.URL), bot.WithNotAsyncHandlers())...)
	if err != nil {
		t.Fatal(err)
	}
	h.tg = b
	group := answer(102)
	group.Message, group.ChannelPost = group.ChannelPost, nil
	group.Message.From = &models.User{ID: 900}
	for i, u := range []*models.Update{answer(102), group, closePress(supportChat)} {
		u.ID = int64(i + 1)
		b.ProcessUpdate(context.Background(), u)
	}
	if api.called("BotState") != 0 || api.called("SupportRecipient") != 2 || api.called("SupportClose") != 1 {
		t.Errorf("вызовы: %v", api.calls)
	}
}
