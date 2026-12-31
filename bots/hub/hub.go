package main

import (
	"context"
	"errors"
	"log/slog"
	"strings"
	"sync/atomic"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// API — что хаб использует от клиента API (реализация — *apiclient.Hub, в тестах — заглушка).
type API interface {
	botmw.API
	Me(ctx context.Context) (*apiclient.Profile, error)
	PatchMe(ctx context.Context, p apiclient.PatchProfile) (*apiclient.Profile, error)
	PutSettings(ctx context.Context, s apiclient.PutSettings) (*apiclient.Settings, error)
	Entitlements(ctx context.Context) (*apiclient.Entitlements, error)
	Referrals(ctx context.Context) (*apiclient.ReferralInfo, error)
	Plans(ctx context.Context) ([]apiclient.PlanInfo, error)

	CreateInvoice(ctx context.Context, planCode string) (*apiclient.Invoice, error)
	PreCheckout(ctx context.Context, req apiclient.PreCheckoutRequest) (*apiclient.PreCheckoutDecision, error)
	RecordPayment(ctx context.Context, req apiclient.SuccessfulPaymentRequest) (*apiclient.RecordedPayment, error)
	Refund(ctx context.Context, chargeID, reason string) (*apiclient.RefundResult, error)
	PaymentByCharge(ctx context.Context, chargeID string) (*apiclient.PaymentLookup, error)
	PaymentSubscription(ctx context.Context) (*apiclient.PaymentSubscription, error)
	SetAutoRenew(ctx context.Context, autoRenew bool, reason string) (*apiclient.SubscriptionInfo, error)

	SupportMessage(ctx context.Context) (*apiclient.SupportThread, error)
	SupportPutTopic(ctx context.Context, topicID int64) error
	SupportAddPost(ctx context.Context, messageID, userMessageID int64) error
	SupportRecipient(ctx context.Context, topicID, replyTo int64) (*apiclient.SupportRecipient, error)
	SupportPutStatus(ctx context.Context, topicID int64, status apiclient.SupportStatus) error
}

// Telegram — методы Bot API, которые использует хаб (их реализует *bot.Bot).
type Telegram interface {
	SendMessage(ctx context.Context, p *bot.SendMessageParams) (*models.Message, error)
	SendPhoto(ctx context.Context, p *bot.SendPhotoParams) (*models.Message, error)
	EditMessageText(ctx context.Context, p *bot.EditMessageTextParams) (*models.Message, error)
	EditMessageCaption(ctx context.Context, p *bot.EditMessageCaptionParams) (*models.Message, error)
	DeleteMessage(ctx context.Context, p *bot.DeleteMessageParams) (bool, error)
	AnswerCallbackQuery(ctx context.Context, p *bot.AnswerCallbackQueryParams) (bool, error)
	CreateInvoiceLink(ctx context.Context, p *bot.CreateInvoiceLinkParams) (string, error)
	AnswerPreCheckoutQuery(ctx context.Context, p *bot.AnswerPreCheckoutQueryParams) (bool, error)
	RefundStarPayment(ctx context.Context, p *bot.RefundStarPaymentParams) (bool, error)
	EditUserStarSubscription(ctx context.Context, p *bot.EditUserStarSubscriptionParams) (bool, error)
	CopyMessage(ctx context.Context, p *bot.CopyMessageParams) (*models.MessageID, error)
	SetMessageReaction(ctx context.Context, p *bot.SetMessageReactionParams) (bool, error)
	CreateForumTopic(ctx context.Context, p *bot.CreateForumTopicParams) (*models.ForumTopic, error)
	CloseForumTopic(ctx context.Context, p *bot.CloseForumTopicParams) (bool, error)
	ReopenForumTopic(ctx context.Context, p *bot.ReopenForumTopicParams) (bool, error)
	PinChatMessage(ctx context.Context, p *bot.PinChatMessageParams) (bool, error)
	EditMessageReplyMarkup(ctx context.Context, p *bot.EditMessageReplyMarkupParams) (*models.Message, error)
	GetChat(ctx context.Context, p *bot.GetChatParams) (*models.ChatFullInfo, error)
}

// Hub — обработчики бота-хаба.
type Hub struct {
	api     API
	tg      Telegram
	state   State
	pending Pending
	live    spa.Store // живое сообщение чата (один экран на чат)
	// gate помнит отказы Rich Messages (общий на бота); noRich выключает их (HUB_RICH_MESSAGES=false): экраны идут обычным текстом.
	gate   spa.RichGate
	noRich bool
	mw     *botmw.Middleware
	cfg    Config
	log    *slog.Logger

	username atomic.Value // Telegram username этого бота (результат getMe)
	support  supportDesk  // поддержка (support.go, support_team.go)
}

func (h *Hub) setUsername(u string) { h.username.Store(u) }

// selfURL — ссылка на этого бота: из getMe, а если ещё неизвестна — из реестра ботов.
func (h *Hub) selfURL(ctx context.Context) string {
	if u, _ := h.username.Load().(string); u != "" {
		return "https://t.me/" + u
	}
	return h.mw.HubURL(ctx)
}

// options — опции Telegram-клиента: все апдейты идут в один диспетчер, middleware общий для всех ботов.
func (h *Hub) options(extra ...bot.Option) []bot.Option {
	opts := []bot.Option{
		bot.WithSkipGetMe(),
		bot.WithErrorsHandler(func(err error) { h.log.Error("telegram", "err", err) }),
		bot.WithAllowedUpdates(bot.AllowedUpdates{"message", "callback_query", "my_chat_member", "pre_checkout_query", "subscription"}),
		bot.WithMiddlewares(h.mw.Wrap),
		bot.WithDefaultHandler(func(ctx context.Context, _ *bot.Bot, u *models.Update) { h.dispatch(ctx, u) }),
	}
	return append(opts, extra...)
}

// dispatch разбирает тип апдейта. Платежи обрабатывает только хаб: остальные боты их не принимают.
func (h *Hub) dispatch(ctx context.Context, u *models.Update) {
	switch {
	case h.cfg.SupportChatID != 0 && botmw.ChatOf(u) == h.cfg.SupportChatID:
		h.onSupportChat(ctx, u)
	case u.PreCheckoutQuery != nil:
		h.onPreCheckout(ctx, u.PreCheckoutQuery)
	case u.Subscription != nil:
		h.onSubscription(ctx, u.Subscription)
	case u.CallbackQuery != nil:
		h.onCallback(ctx, u.CallbackQuery)
	case u.Message != nil:
		if u.Message.SuccessfulPayment != nil {
			h.onSuccessfulPayment(ctx, u.Message)
			return
		}
		h.onMessage(ctx, u.Message)
	}
}

// ---------- показ экранов ----------

// menu — главное меню; при включённом миниаппе первой стоит кнопка, которая его открывает.
func (h *Hub) menu(ctx context.Context, lang, from string) View {
	v := menuView(lang, from)
	if url := h.mw.AppLink(ctx, "home"); url != "" {
		v.Rows = append([][]Button{row(urlBtn(i18n.T(lang, "hub.btn_app"), url))}, v.Rows...)
	}
	if h.supportOn() {
		v.Rows = append(v.Rows, row(btn(i18n.T(lang, "hub.btn_support"), actSupport)))
	}
	return v
}

// screen — «одностраничный» показ: у чата один живой экран, который правится на месте (libs/go/spa).
func (h *Hub) screen() *spa.Screen {
	return &spa.Screen{TG: h.tg, Store: h.live, Log: h.log, Gate: &h.gate, NoRich: h.noRich}
}

// send показывает экран в ответ на команду или текст: правит живое сообщение чата (или отправляет первое).
func (h *Hub) send(ctx context.Context, chatID int64, v View) {
	h.screen().ShowLive(ctx, chatID, v)
}

// notify доставляет уведомление новым сообщением (правка не даёт пуш); прежний экран убирается, новое сообщение становится живым.
func (h *Hub) notify(ctx context.Context, chatID int64, v View) {
	h.screen().Push(ctx, chatID, v)
}

// show показывает экран: в ответ на кнопку правит то же сообщение (устаревший живой экран удаляется), на команду — живое.
func (h *Hub) show(ctx context.Context, s *botmw.Session, msgID int, v View) {
	if msgID == 0 {
		h.send(ctx, s.ChatID, v)
		return
	}
	h.screen().Show(ctx, s.ChatID, spa.Ref{ID: msgID}, v)
}

func (h *Hub) answer(ctx context.Context, id, text string) {
	if _, err := h.tg.AnswerCallbackQuery(ctx, &bot.AnswerCallbackQueryParams{CallbackQueryID: id, Text: text}); err != nil {
		h.log.Warn("answer callback", "err", err)
	}
}

// fail показывает понятную ошибку; подробности только в лог (с идентификатором запроса).
func (h *Hub) fail(ctx context.Context, s *botmw.Session, msgID int, key string, err error) {
	h.log.Error("hub action failed", "request_id", s.RequestID, "screen_error", key, "err", err)
	h.show(ctx, s, msgID, simpleView(i18n.T(s.Lang, key), toMenu(s.Lang)))
}

// ---------- сообщения ----------

func (h *Hub) onMessage(ctx context.Context, m *models.Message) {
	s := botmw.SessionFrom(ctx)
	if s == nil {
		return
	}
	text := strings.TrimSpace(m.Text)
	cmd, args, _ := strings.Cut(text, " ")
	cmd, _, _ = strings.Cut(cmd, "@")
	if !strings.HasPrefix(cmd, "/") && h.onSupportMessage(ctx, s, m) {
		return
	}
	h.screen().Forget(ctx, s.ChatID, m.ID) // сообщение пользователя не остаётся в чате: экран правится на месте
	switch cmd {
	case "/start":
		h.cmdStart(ctx, s)
	case "/menu":
		_ = h.state.Clear(ctx, s.TelegramID)
		h.send(ctx, s.ChatID, h.menu(ctx, s.Lang, ""))
	case "/help":
		h.send(ctx, s.ChatID, helpView(s.Lang, h.supportOn()))
	case "/support":
		h.askSupport(ctx, s, 0, stateSupport)
	case "/paysupport":
		h.askSupport(ctx, s, 0, stateSupportPay)
	case "/terms":
		h.send(ctx, s.ChatID, simpleView(h.termsText(s.Lang), toMenu(s.Lang)))
	case "/refund":
		h.cmdRefund(ctx, s, strings.TrimSpace(args))
	default:
		if strings.HasPrefix(cmd, "/") {
			h.send(ctx, s.ChatID, h.menu(ctx, s.Lang, ""))
			return
		}
		if st, _ := h.state.Get(ctx, s.TelegramID); st == stateAwaitTZ {
			h.onTimezoneInput(ctx, s, text)
			return
		}
		h.send(ctx, s.ChatID, simpleView(i18n.T(s.Lang, "hub.unknown"), toMenu(s.Lang)))
	}
}

func (h *Hub) paySupportText(lang string) string {
	if h.cfg.SupportContact != "" {
		return i18n.T(lang, "hub.paysupport", "contact", h.cfg.SupportContact)
	}
	return i18n.T(lang, "hub.paysupport_none")
}

func (h *Hub) termsText(lang string) string {
	if h.cfg.TermsURL != "" {
		return i18n.T(lang, "hub.terms_url", "url", h.cfg.TermsURL)
	}
	return i18n.T(lang, "hub.terms_default")
}

// cmdStart: меню; по deep-link `plan_*` открывает витрину, `from_<бот>` показывает, откуда пришёл человек.
// Реферальный код middleware уже передал API на первом вызове.
func (h *Hub) cmdStart(ctx context.Context, s *botmw.Session) {
	_ = h.state.Clear(ctx, s.TelegramID)
	if s.Start.Raw == startSupport {
		h.askSupport(ctx, s, 0, stateSupport)
		return
	}
	if s.Start.Plan != "" {
		// Один экран: приветствие «вы пришли из бота …» стоит над витриной.
		h.showProWith(ctx, s, 0, i18n.T(s.Lang, "hub.from_bot", "bot", orDash(s.Start.From))+"\n\n")
		return
	}
	h.send(ctx, s.ChatID, h.menu(ctx, s.Lang, s.Start.From))
}

func orDash(v string) string {
	if v == "" {
		return "—"
	}
	return v
}

// ---------- кнопки ----------

func (h *Hub) onCallback(ctx context.Context, q *models.CallbackQuery) {
	s := botmw.SessionFrom(ctx)
	if s == nil {
		return
	}
	msgID := 0
	if q.Message.Message != nil {
		msgID = q.Message.Message.ID
	}
	cb, ok := parseCallback(q.Data)
	if !ok {
		h.answer(ctx, q.ID, "")
		return
	}
	toast := ""
	switch cb.Action {
	case actMenu:
		_ = h.state.Clear(ctx, s.TelegramID)
		h.show(ctx, s, msgID, h.menu(ctx, s.Lang, ""))
	case actBots:
		h.showBots(ctx, s, msgID)
	case actPlan:
		h.showPlan(ctx, s, msgID)
	case actPro:
		h.showPro(ctx, s, msgID)
	case actBuy:
		h.buy(ctx, s, msgID, cb.Arg(0))
	case actCancel:
		toast = h.cancelAutoRenew(ctx, s, msgID, cb.Arg(0) == "y")
	case actResume:
		toast = h.resumeAutoRenew(ctx, s, msgID)
	case actFriends:
		h.showFriends(ctx, s, msgID)
	case actHelp:
		h.show(ctx, s, msgID, helpView(s.Lang, h.supportOn()))
	case actSupport:
		h.supportAction(ctx, s, q, msgID, cb.Arg(0))
	case actSettings, actTZ, actLang, actDubs, actDigest, actQuiet, actNotif:
		toast = h.settingsAction(ctx, s, msgID, cb)
	}
	h.answer(ctx, q.ID, toast)
}

func (h *Hub) showBots(ctx context.Context, s *botmw.Session, msgID int) {
	bots, err := h.api.Bots(ctx)
	if err != nil {
		h.fail(ctx, s, msgID, "hub.err_generic", err)
		return
	}
	h.show(ctx, s, msgID, botsView(s.Lang, bots))
}

func (h *Hub) timezone(ctx context.Context) string {
	if p, err := h.api.Me(ctx); err == nil {
		return p.Timezone
	}
	return "UTC"
}

func (h *Hub) showPlan(ctx context.Context, s *botmw.Session, msgID int) {
	ent, err := h.api.Entitlements(ctx)
	if err != nil {
		h.fail(ctx, s, msgID, "hub.err_generic", err)
		return
	}
	h.show(ctx, s, msgID, planView(s.Lang, ent, h.timezone(ctx)))
}

func (h *Hub) showPro(ctx context.Context, s *botmw.Session, msgID int) {
	h.showProWith(ctx, s, msgID, "")
}

func (h *Hub) showProWith(ctx context.Context, s *botmw.Session, msgID int, intro string) {
	plans, err := h.api.Plans(ctx)
	if err != nil {
		h.fail(ctx, s, msgID, "hub.err_generic", err)
		return
	}
	ent, err := h.api.Entitlements(ctx)
	if err != nil {
		ent = nil // витрину можно показать и без сведений о текущем тарифе
	}
	v := proView(s.Lang, plans, ent)
	v.Text = intro + v.Text
	h.show(ctx, s, msgID, v)
}

func (h *Hub) showFriends(ctx context.Context, s *botmw.Session, msgID int) {
	ref, err := h.api.Referrals(ctx)
	if err != nil {
		h.fail(ctx, s, msgID, "hub.err_generic", err)
		return
	}
	h.show(ctx, s, msgID, friendsView(s.Lang, ref, h.selfURL(ctx)))
}

// ---------- настройки ----------

func (h *Hub) showSettings(ctx context.Context, s *botmw.Session, msgID int) {
	p, err := h.api.Me(ctx)
	if err != nil {
		h.fail(ctx, s, msgID, "hub.err_generic", err)
		return
	}
	h.show(ctx, s, msgID, settingsView(s.Lang, p, len(supportedLanguages()) > 1))
}

func supportedLanguages() []string {
	var out []string
	for _, l := range []string{"ru", "en"} {
		if i18n.Supported(l) {
			out = append(out, l)
		}
	}
	return out
}

// settingsAction обрабатывает кнопки раздела «Настройки». Все изменения — «установить значение», а не «переключить»:
// повторное нажатие и повторная доставка апдейта безопасны.
func (h *Hub) settingsAction(ctx context.Context, s *botmw.Session, msgID int, cb callback) string {
	lang := s.Lang
	arg := cb.Arg(0)
	switch cb.Action {
	case actSettings:
		_ = h.state.Clear(ctx, s.TelegramID)
		h.showSettings(ctx, s, msgID)
	case actTZ:
		switch arg {
		case "":
			h.show(ctx, s, msgID, timezoneView(lang))
		case "other":
			if err := h.state.Set(ctx, s.TelegramID, stateAwaitTZ, stateTTL); err != nil {
				h.fail(ctx, s, msgID, "hub.err_generic", err)
				return ""
			}
			h.show(ctx, s, msgID, simpleView(i18n.T(lang, "hub.tz_prompt"), backTo(lang, actTZ)))
		default:
			if err := h.setTimezone(ctx, s, arg); err != nil {
				h.show(ctx, s, msgID, simpleView(i18n.T(lang, "hub.settings_failed"), backTo(lang, actSettings)))
				return ""
			}
			h.showSettings(ctx, s, msgID)
			return i18n.T(lang, "hub.saved")
		}
	case actLang:
		if arg == "" {
			h.show(ctx, s, msgID, languageView(lang))
			return ""
		}
		if _, err := h.api.PatchMe(ctx, apiclient.PatchProfile{Language: &arg}); err != nil {
			h.show(ctx, s, msgID, simpleView(i18n.T(lang, "hub.settings_failed"), backTo(lang, actSettings)))
			return ""
		}
		s.Lang = i18n.Lang(arg)
		h.showSettings(ctx, s, msgID)
		return i18n.T(s.Lang, "hub.saved")
	case actDubs:
		choice := apiclient.Dubs(arg)
		if !choice.Valid() {
			h.show(ctx, s, msgID, dubsView(lang))
			return ""
		}
		if _, err := h.api.PatchMe(ctx, apiclient.PatchProfile{Dubs: &choice}); err != nil {
			h.show(ctx, s, msgID, simpleView(i18n.T(lang, "hub.settings_failed"), backTo(lang, actSettings)))
			return ""
		}
		h.showSettings(ctx, s, msgID)
		return i18n.T(lang, "hub.saved")
	case actDigest:
		if arg == "" {
			h.show(ctx, s, msgID, digestView(lang))
			return ""
		}
		return h.updateSettings(ctx, s, msgID, func(cur *apiclient.PutSettings) { cur.DigestTime = arg })
	case actQuiet:
		if arg == "" {
			h.show(ctx, s, msgID, quietView(lang))
			return ""
		}
		return h.updateSettings(ctx, s, msgID, func(cur *apiclient.PutSettings) {
			if arg == "off" || len(arg) != 9 {
				cur.QuietFrom, cur.QuietTo = nil, nil
				return
			}
			from, to := arg[:2]+":"+arg[2:4], arg[5:7]+":"+arg[7:9]
			cur.QuietFrom, cur.QuietTo = &from, &to
		})
	case actNotif:
		return h.updateSettings(ctx, s, msgID, func(cur *apiclient.PutSettings) { cur.NotificationsEnabled = arg == "1" })
	}
	return ""
}

func (h *Hub) setTimezone(ctx context.Context, s *botmw.Session, tz string) error {
	_, err := h.api.PatchMe(ctx, apiclient.PatchProfile{Timezone: &tz})
	return err
}

// updateSettings читает текущие настройки, применяет изменение и сохраняет (PUT заменяет объект целиком).
func (h *Hub) updateSettings(ctx context.Context, s *botmw.Session, msgID int, change func(*apiclient.PutSettings)) string {
	p, err := h.api.Me(ctx)
	if err != nil {
		h.fail(ctx, s, msgID, "hub.err_generic", err)
		return ""
	}
	cur := apiclient.PutSettings{
		DigestTime:           p.Settings.DigestTime,
		NotificationsEnabled: p.Settings.NotificationsEnabled,
		QuietFrom:            p.Settings.QuietFrom,
		QuietTo:              p.Settings.QuietTo,
	}
	change(&cur)
	if _, err := h.api.PutSettings(ctx, cur); err != nil {
		h.fail(ctx, s, msgID, "hub.settings_failed", err)
		return ""
	}
	h.showSettings(ctx, s, msgID)
	return i18n.T(s.Lang, "hub.saved")
}

// onTimezoneInput: пользователь ввёл название часового пояса текстом. Проверяет API (по базе часовых поясов Postgres).
func (h *Hub) onTimezoneInput(ctx context.Context, s *botmw.Session, text string) {
	if err := h.setTimezone(ctx, s, text); err != nil {
		var ae *apiclient.APIError
		if errors.As(err, &ae) && ae.Code == "invalid_payload" {
			h.send(ctx, s.ChatID, simpleView(i18n.T(s.Lang, "hub.tz_bad"), toMenu(s.Lang)))
			return // остаёмся в режиме ввода
		}
		h.send(ctx, s.ChatID, simpleView(i18n.T(s.Lang, "hub.settings_failed"), toMenu(s.Lang)))
		return
	}
	_ = h.state.Clear(ctx, s.TelegramID)
	p, err := h.api.Me(ctx)
	if err != nil {
		h.send(ctx, s.ChatID, simpleView(i18n.T(s.Lang, "hub.saved"), toMenu(s.Lang)))
		return
	}
	v := settingsView(s.Lang, p, len(supportedLanguages()) > 1)
	v.Text = i18n.T(s.Lang, "hub.tz_saved", "tz", p.Timezone) + "\n\n" + v.Text
	h.send(ctx, s.ChatID, v)
}
