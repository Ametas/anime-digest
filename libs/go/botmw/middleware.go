// Package botmw — общий middleware и помощники для всех ботов экосистемы (go-telegram/bot).
//
// На каждый апдейт middleware: создаёт пользователя через API (первый же вызов с `X-On-Behalf-Of`), обновляет
// last_seen_at и статус пары «пользователь × бот», разбирает deep-link `/start`, передаёт в API сквозной `X-Request-Id`
// и обрабатывает `my_chat_member` (блокировка и разблокировка бота). Результат кладётся в контекст ([Session]).
package botmw

import (
	"context"
	"crypto/rand"
	"encoding/hex"
	"fmt"
	"log/slog"
	"strings"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// API — то, что нужно middleware от клиента хаба (его реализует *apiclient.Hub).
type API interface {
	BotState(ctx context.Context, req apiclient.BotStateRequest) (*apiclient.BotState, error)
	Bots(ctx context.Context) ([]apiclient.BotInfo, error)
}

// AllowedUpdates — апдейты, которые нужны middleware (передаются в bot.WithAllowedUpdates обычным ботом).
var AllowedUpdates = []string{"message", "callback_query", "my_chat_member"}

type Config struct {
	API     API
	BotCode string // код этого бота в реестре, например "diary"
	Log     *slog.Logger
	// Groups — бот работает и в группах (чат модерации). Остальные отвечают только в личке: в группе их экраны показали бы всем чужие данные.
	Groups bool
	// ServiceChat — служебная группа бота (поддержка у хаба): его апдейты проходят к обработчику как есть, без пользователя и сессии.
	ServiceChat int64
	// StateTimeout — потолок на вызов API из middleware (по умолчанию 3 с): медленный API не должен
	// задерживать ответ пользователю, а для платежей — упираться в 10 секунд Telegram.
	StateTimeout time.Duration
	// LinksTTL — как долго помнить ссылку на бота-хаба (по умолчанию 10 минут).
	LinksTTL time.Duration
}

// Middleware создаётся один раз на бота.
type Middleware struct {
	cfg   Config
	links *links
}

func New(cfg Config) *Middleware {
	if cfg.Log == nil {
		cfg.Log = slog.Default()
	}
	if cfg.StateTimeout == 0 {
		cfg.StateTimeout = 3 * time.Second
	}
	if cfg.LinksTTL == 0 {
		cfg.LinksTTL = 10 * time.Minute
	}
	return &Middleware{cfg: cfg, links: &links{api: cfg.API, ttl: cfg.LinksTTL}}
}

// Session — что middleware узнал про апдейт.
type Session struct {
	TelegramID int64
	ChatID     int64
	Username   string
	Lang       string // язык из профиля (`docs/i18n-design.md`); язык самого Telegram на него не влияет
	// Start заполнен, если апдейт — команда /start; IsStart показывает саму команду.
	Start   StartParams
	IsStart bool
	// State — состояние пары «пользователь × бот» из API; nil, если API не ответил.
	State     *apiclient.BotState
	RequestID string
}

type sessionKey struct{}

// SessionFrom достаёт сессию; nil, если у апдейта нет пользователя (например, пост канала).
func SessionFrom(ctx context.Context) *Session {
	s, _ := ctx.Value(sessionKey{}).(*Session)
	return s
}

// ChatOf — чат, из которого пришли сообщение или нажатие кнопки; 0 у остальных апдейтов.
func ChatOf(u *models.Update) int64 {
	switch {
	case u.Message != nil:
		return u.Message.Chat.ID
	case u.CallbackQuery != nil && u.CallbackQuery.Message.Message != nil:
		return u.CallbackQuery.Message.Message.Chat.ID
	case u.CallbackQuery != nil && u.CallbackQuery.Message.InaccessibleMessage != nil:
		return u.CallbackQuery.Message.InaccessibleMessage.Chat.ID
	}
	return 0
}

type actor struct {
	user *models.User
	chat int64
	typ  string // тип чата
}

func actorOf(u *models.Update) (actor, bool) {
	switch {
	case u.Message != nil && u.Message.From != nil:
		return actor{u.Message.From, u.Message.Chat.ID, string(u.Message.Chat.Type)}, true
	case u.EditedMessage != nil && u.EditedMessage.From != nil:
		return actor{u.EditedMessage.From, u.EditedMessage.Chat.ID, string(u.EditedMessage.Chat.Type)}, true
	case u.CallbackQuery != nil:
		a := actor{user: &u.CallbackQuery.From, chat: u.CallbackQuery.From.ID, typ: "private"}
		if m := u.CallbackQuery.Message.Message; m != nil {
			a.chat, a.typ = m.Chat.ID, string(m.Chat.Type)
		} else if m := u.CallbackQuery.Message.InaccessibleMessage; m != nil {
			a.chat, a.typ = m.Chat.ID, string(m.Chat.Type)
		}
		return a, true
	case u.MyChatMember != nil:
		return actor{&u.MyChatMember.From, u.MyChatMember.Chat.ID, string(u.MyChatMember.Chat.Type)}, true
	case u.PreCheckoutQuery != nil && u.PreCheckoutQuery.From != nil:
		return actor{u.PreCheckoutQuery.From, u.PreCheckoutQuery.From.ID, "private"}, true
	case u.Subscription != nil:
		return actor{&u.Subscription.User, u.Subscription.User.ID, "private"}, true
	}
	return actor{}, false
}

// blockEvent переводит смену статуса бота в чате в событие API.
// Для личных чатов Telegram присылает my_chat_member только при блокировке и разблокировке бота пользователем.
func blockEvent(m *models.ChatMemberUpdated) apiclient.BotEvent {
	switch m.NewChatMember.Type {
	case models.ChatMemberTypeBanned:
		return apiclient.BotEventBlocked
	case models.ChatMemberTypeLeft:
		return apiclient.BotEventLeft
	default: // member, restricted, administrator, creator
		return apiclient.BotEventUnblocked
	}
}

// DisplayName — имя пользователя в Telegram (имя и фамилия): друзья видят его, пока человек не задал своё.
func DisplayName(u *models.User) string {
	return strings.TrimSpace(strings.TrimSpace(u.FirstName) + " " + strings.TrimSpace(u.LastName))
}

func newRequestID(updateID int64) string {
	var b [4]byte
	_, _ = rand.Read(b[:])
	return fmt.Sprintf("u%d-%s", updateID, hex.EncodeToString(b[:]))
}

// outside — апдейт из группы или канала для бота, который работает только в личке. Смену своего статуса в чате и оплату пропускаем: оплату
// терять нельзя, где бы её ни провели.
func (m *Middleware) outside(a actor, u *models.Update) bool {
	if m.cfg.Groups || a.typ == "" || a.typ == string(models.ChatTypePrivate) || u.MyChatMember != nil {
		return false
	}
	return u.Message == nil || u.Message.SuccessfulPayment == nil
}

// refuse отвечает на кнопку, оставшуюся в группе; на сообщения бот молчит, чтобы не мешать разговору.
func (m *Middleware) refuse(ctx context.Context, b *bot.Bot, u *models.Update) {
	if u.CallbackQuery == nil || b == nil {
		return
	}
	text := i18n.T(i18n.Lang(u.CallbackQuery.From.LanguageCode), "mw.private_only")
	if _, err := b.AnswerCallbackQuery(ctx, &bot.AnswerCallbackQueryParams{CallbackQueryID: u.CallbackQuery.ID, Text: text}); err != nil {
		m.cfg.Log.Debug("answer callback", "err", err)
	}
}

// Wrap — middleware для bot.WithMiddlewares.
func (m *Middleware) Wrap(next bot.HandlerFunc) bot.HandlerFunc {
	return func(ctx context.Context, b *bot.Bot, update *models.Update) {
		if m.cfg.ServiceChat != 0 && ChatOf(update) == m.cfg.ServiceChat {
			next(ctx, b, update)
			return
		}
		a, ok := actorOf(update)
		if ok && m.outside(a, update) {
			m.refuse(ctx, b, update) // пользователя тоже не заводим: он к боту не обращался
			return
		}
		if !ok || a.user == nil || a.user.IsBot {
			next(ctx, b, update)
			return
		}
		s := &Session{
			TelegramID: a.user.ID,
			ChatID:     a.chat,
			Username:   a.user.Username,
			Lang:       i18n.Default, // API не ответил — язык неизвестен
			RequestID:  newRequestID(update.ID),
		}
		ctx = apiclient.WithRequestID(apiclient.WithUser(ctx, s.TelegramID), s.RequestID)

		req := apiclient.BotStateRequest{Event: apiclient.BotEventSeen}
		if a.typ == "private" || a.typ == "" {
			req.ChatId = &s.ChatID
		}
		if s.Username != "" {
			req.Username = &s.Username
		}
		if name := DisplayName(a.user); name != "" {
			req.DisplayName = &name
		}
		switch {
		case update.MyChatMember != nil:
			if a.typ != "private" {
				next(ctx, b, update) // группы и каналы хаб не отслеживает
				return
			}
			req.Event = blockEvent(update.MyChatMember)
		case update.Message != nil:
			if sp, isStart := ParseStartText(update.Message.Text); isStart {
				s.IsStart, s.Start = true, sp
				req.Event = apiclient.BotEventStart
				if sp.Ref != "" {
					// Код приглашения идёт в самом первом вызове: API учтёт его, только если этот вызов создаст пользователя.
					ctx = apiclient.WithReferralCode(ctx, sp.Ref)
				}
			}
		}

		callCtx, cancel := context.WithTimeout(ctx, m.cfg.StateTimeout)
		state, err := m.cfg.API.BotState(callCtx, req)
		cancel()
		if err != nil {
			// Не роняем апдейт: бот продолжает работать, а API-вызовы в обработчиках сами вернут ошибку.
			m.cfg.Log.Warn("bot-state failed", "request_id", s.RequestID, "bot", m.cfg.BotCode, "event", string(req.Event), "err", err)
		}
		s.State = state
		if state != nil {
			s.Lang = i18n.Lang(state.Language)
		}

		if update.MyChatMember != nil {
			return // обновление статуса — вся обработка
		}
		next(context.WithValue(ctx, sessionKey{}, s), b, update)
	}
}

// ContextWithSession кладёт сессию в контекст вручную: для тестов обработчиков, которые читают SessionFrom.
func ContextWithSession(ctx context.Context, s *Session) context.Context {
	return context.WithValue(ctx, sessionKey{}, s)
}
