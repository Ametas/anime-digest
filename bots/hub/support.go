package main

import (
	"context"
	"errors"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/forum"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// Поддержка (docs/support.md). Человек пишет в личку, бот копирует сообщения в его топик в закрытой группе команды; ответы команды бот
// копирует человеку (support_team.go). Топики, лимит и отметку «спам» хранит API, текст переписки остаётся только в Telegram.

// startSupport — `/start support`: ссылка с сайта открывает хаб сразу на вводе вопроса.
const startSupport = "support"

// supportTTL — сколько после вопроса или ответа команды обычные сообщения уходят в поддержку.
const supportTTL = 24 * time.Hour

// errSpam — человек отмечен как спам, его сообщение никому не передано.
var errSpam = errors.New("support: the person is marked as spam")

type supportDesk struct {
	// off — группа не подходит (открыта для всех или без топиков): переписку в неё отправлять нельзя.
	off atomic.Bool
	// sending не даёт сообщениям одного человека (альбому) завести два топика.
	sending [32]sync.Mutex
}

func (h *Hub) supportOn() bool { return h.cfg.SupportChatID != 0 && !h.support.off.Load() }

// checkSupportChat на старте проверяет, что группа доступна боту, закрыта от посторонних и разбита на топики.
func (h *Hub) checkSupportChat(ctx context.Context) {
	if h.cfg.SupportChatID == 0 {
		return
	}
	chat, err := h.tg.GetChat(ctx, &bot.GetChatParams{ChatID: h.cfg.SupportChatID})
	switch {
	case err != nil:
		h.log.Error("support chat is not available: add the bot as an administrator", "err", err)
	case chat.Username != "":
		h.support.off.Store(true)
		h.log.Error("support is off: the chat is public, make it private", "username", chat.Username)
	case !chat.IsForum:
		h.support.off.Store(true)
		h.log.Error("support is off: the chat has no topics, turn them on in the group settings")
	}
}

// ---------- личка ----------

// askSupport просит описать вопрос. Поддержка через бота не настроена — показываем, куда писать по оплате.
func (h *Hub) askSupport(ctx context.Context, s *botmw.Session, msgID int, state string) {
	if !h.supportOn() {
		h.show(ctx, s, msgID, simpleView(h.paySupportText(s.Lang), toMenu(s.Lang)))
		return
	}
	if err := h.state.Set(ctx, s.TelegramID, state, supportTTL); err != nil {
		h.fail(ctx, s, msgID, "hub.err_generic", err)
		return
	}
	h.show(ctx, s, msgID, supportPrompt(s.Lang, state))
}

func supportPrompt(lang, state string) View {
	key := "hub.support_prompt"
	if state == stateSupportPay {
		key = "hub.support_prompt_pay"
	}
	return supportView(lang, key)
}

// supportView — экран поддержки: первая строка текста — заголовок, остальное под ним. Кнопки стоят над возвратом в меню.
func supportView(lang, key string, rows ...[]Button) View {
	title, body, _ := strings.Cut(i18n.T(lang, key), "\n")
	rich := "<p><b>" + spa.HTMLEscape(title) + "</b></p>"
	for _, p := range strings.Split(body, "\n\n") {
		rich += "<p>" + spa.HTMLEscape(p) + "</p>"
	}
	return View{
		Text: "*" + spa.EscapeMarkdown(title) + "*\n\n" + spa.EscapeMarkdown(body), Markdown: true, Plain: title + "\n\n" + body,
		Rich: rich, Rows: append(rows, toMenu(lang)),
	}
}

func (h *Hub) supportAction(ctx context.Context, s *botmw.Session, q *models.CallbackQuery, msgID int, arg string) {
	if arg == "" || !h.supportOn() {
		h.askSupport(ctx, s, msgID, stateSupport)
		return
	}
	if arg == "r" { // кнопка стоит под ответом команды: его не правим, приглашение приходит ниже
		if err := h.state.Set(ctx, s.TelegramID, stateSupport, supportTTL); err != nil {
			h.log.Error("support state", "request_id", s.RequestID, "err", err)
		}
		h.notify(ctx, s.ChatID, supportPrompt(s.Lang, stateSupport))
		return
	}
	if id, err := strconv.Atoi(arg); err == nil && id > 0 {
		h.sendToSupport(ctx, s, &q.From, id, stateSupport)
	}
}

// copyable — сообщение с содержимым, которое Telegram разрешает копировать (служебные «закреплено», «вступил» сюда не входят).
func copyable(m *models.Message) bool {
	return m.Text != "" || len(m.Photo) > 0 || m.Video != nil || m.Document != nil || m.Voice != nil || m.Audio != nil ||
		m.VideoNote != nil || m.Animation != nil || m.Sticker != nil || m.Contact != nil || m.Location != nil
}

// onSupportMessage забирает обычное сообщение: в разговоре с поддержкой отправляет его, вне разговора предлагает отправить.
// Такие сообщения бот не удаляет: это переписка. false — сообщение не для поддержки.
func (h *Hub) onSupportMessage(ctx context.Context, s *botmw.Session, m *models.Message) bool {
	if !h.supportOn() || !copyable(m) {
		return false
	}
	switch state, _ := h.state.Get(ctx, s.TelegramID); state {
	case stateSupport, stateSupportPay:
		h.sendToSupport(ctx, s, m.From, m.ID, state)
	case "":
		h.notify(ctx, s.ChatID, supportView(s.Lang, "hub.support_offer", row(btn(i18n.T(s.Lang, "hub.btn_support_send"), actSupport, strconv.Itoa(m.ID)))))
	default:
		return false
	}
	return true
}

func (h *Hub) sendToSupport(ctx context.Context, s *botmw.Session, from *models.User, msgID int, state string) {
	lock := &h.support.sending[uint64(s.TelegramID)%uint64(len(h.support.sending))]
	lock.Lock()
	defer lock.Unlock()

	started, err := h.relay(ctx, s, from, msgID, state == stateSupportPay)
	if err != nil {
		key := "hub.support_failed"
		switch {
		case errors.Is(err, errSpam):
			key = "hub.support_spam"
		case apiclient.IsCode(err, "rate_limited"):
			key = "hub.support_many"
		default:
			h.log.Error("support relay", "request_id", s.RequestID, "err", err)
		}
		h.notify(ctx, s.ChatID, supportView(s.Lang, key))
		return
	}
	// Сообщение бота всегда последнее в чате: прежнее «Доставлено» удаляется, новое приходит под сообщением человека.
	key := "hub.support_delivered"
	if started {
		key = "hub.support_sent"
	}
	h.notify(ctx, s.ChatID, supportView(s.Lang, key))
	if err := h.state.Set(ctx, s.TelegramID, state, supportTTL); err != nil {
		h.log.Warn("support state", "request_id", s.RequestID, "err", err)
	}
}

// relay копирует сообщение в топик человека. Топика ещё нет или его удалили — создаёт. started — этим сообщением начался разговор.
func (h *Hub) relay(ctx context.Context, s *botmw.Session, from *models.User, msgID int, payment bool) (started bool, err error) {
	thread, err := h.api.SupportMessage(ctx)
	if err != nil {
		return false, err
	}
	if thread.State == apiclient.SupportStateSpam {
		return false, errSpam
	}
	started = thread.State == apiclient.SupportStateStarted
	topic := int(ptr(thread.TopicId))
	if started && topic != 0 {
		h.openTopic(ctx, topic)
	}
	for range 2 {
		if topic == 0 {
			if topic, err = h.newTopic(ctx, from, thread.Person); err != nil {
				return started, err
			}
		}
		if err = h.copyToTopic(ctx, s, topic, msgID, started && payment); !forum.Gone(err) {
			return started, err
		}
		topic = 0
	}
	return started, err
}

func (h *Hub) copyToTopic(ctx context.Context, s *botmw.Session, topic, msgID int, payment bool) error {
	chat := h.cfg.SupportChatID
	if payment {
		if _, err := h.tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: chat, MessageThreadID: topic, Text: i18n.T(supportLang, "hub.support_pay"), DisableNotification: true}); err != nil {
			return err
		}
	}
	c, err := h.tg.CopyMessage(ctx, &bot.CopyMessageParams{ChatID: chat, MessageThreadID: topic, FromChatID: s.ChatID, MessageID: msgID})
	if err != nil {
		return err
	}
	// Сообщение уже у команды: просить человека повторить нельзя. Без связи пропадёт только цитата в ответе.
	if err := h.api.SupportAddPost(ctx, int64(c.ID), int64(msgID)); err != nil {
		h.log.Error("support post is not linked", "message_id", c.ID, "err", err)
	}
	return nil
}

// react — отметка команде, что ответ дошёл. Реакции в чате могут быть выключены, это не ошибка.
func (h *Hub) react(ctx context.Context, chat int64, msgID int, emoji string) {
	if _, err := h.tg.SetMessageReaction(ctx, &bot.SetMessageReactionParams{ChatID: chat, MessageID: msgID, Reaction: []models.ReactionType{{
		Type:              models.ReactionTypeTypeEmoji,
		ReactionTypeEmoji: &models.ReactionTypeEmoji{Type: models.ReactionTypeTypeEmoji, Emoji: emoji},
	}}}); err != nil {
		h.log.Debug("support reaction", "err", err)
	}
}
