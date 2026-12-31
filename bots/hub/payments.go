package main

import (
	"context"
	"errors"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// Telegram ждёт ответ на pre_checkout_query 10 секунд: на вызов API отводим 6, остальное на ответ Telegram.
// Переменные, а не константы, чтобы тесты могли сократить бюджет.
var (
	preCheckoutAPIBudget    = 6 * time.Second
	preCheckoutAnswerBudget = 3 * time.Second
)

const maxPendingAttempts = 500

func trimRunes(s string, n int) string {
	if utf8.RuneCountInString(s) <= n {
		return s
	}
	return string([]rune(s)[:n])
}

// ---------- счёт ----------

// buy выставляет счёт: сервер определяет цену и срок, бот только создаёт ссылку на оплату в Telegram.
func (h *Hub) buy(ctx context.Context, s *botmw.Session, msgID int, planCode string) {
	lang := s.Lang
	inv, err := h.api.CreateInvoice(ctx, planCode)
	if err != nil {
		key := "hub.err_invoice"
		switch {
		case apiclient.IsCode(err, "already_subscribed"):
			key = "hub.err_subscribed"
		case apiclient.IsCode(err, "not_found"), apiclient.IsCode(err, "invalid_payload"):
			key = "hub.err_plan"
		}
		h.log.Warn("create invoice failed", "request_id", s.RequestID, "plan", planCode, "err", err)
		h.show(ctx, s, msgID, simpleView(i18n.T(lang, key), backTo(lang, actPro)))
		return
	}
	days := int32(0)
	if inv.PeriodDays != nil {
		days = *inv.PeriodDays
	}
	params := &bot.CreateInvoiceLinkParams{
		Title:       trimRunes(i18n.T(lang, "hub.invoice_title", "name", inv.PlanName, "days", days), 32),
		Description: trimRunes(i18n.T(lang, "hub.invoice_desc", "name", inv.PlanName), 255),
		Payload:     inv.Payload,
		Currency:    inv.Currency, // XTR: Stars, провайдер платежей не нужен
		Prices:      []models.LabeledPrice{{Label: trimRunes(i18n.T(lang, "hub.invoice_label", "name", inv.PlanName), 32), Amount: int(inv.Amount)}},
	}
	if inv.SubscriptionPeriod != nil {
		params.SubscriptionPeriod = int(*inv.SubscriptionPeriod)
	}
	link, err := h.tg.CreateInvoiceLink(ctx, params)
	if err != nil {
		h.log.Error("createInvoiceLink failed", "request_id", s.RequestID, "plan", planCode, "err", err)
		h.show(ctx, s, msgID, simpleView(i18n.T(lang, "hub.err_invoice"), backTo(lang, actPro)))
		return
	}
	h.show(ctx, s, msgID, invoiceView(lang, inv, link))
}

// langOf — язык из профиля человека, от которого пришёл апдейт.
func langOf(ctx context.Context) string {
	if s := botmw.SessionFrom(ctx); s != nil {
		return s.Lang
	}
	return i18n.Default
}

// ---------- pre-checkout ----------

// onPreCheckout проверяет платёж на стороне API и отвечает Telegram в срок. Любая внутренняя ошибка = отказ:
// деньги при этом не списываются, пользователь просто повторит.
func (h *Hub) onPreCheckout(ctx context.Context, q *models.PreCheckoutQuery) {
	lang := langOf(ctx)
	if q.From != nil {
		ctx = apiclient.WithUser(ctx, q.From.ID)
	}
	apiCtx, cancel := context.WithTimeout(ctx, preCheckoutAPIBudget)
	dec, err := h.api.PreCheckout(apiCtx, apiclient.PreCheckoutRequest{
		Payload: q.InvoicePayload, Currency: q.Currency, TotalAmount: int64(q.TotalAmount),
	})
	cancel()

	answer := &bot.AnswerPreCheckoutQueryParams{PreCheckoutQueryID: q.ID, OK: true}
	switch {
	case err != nil:
		h.log.Error("pre-checkout check failed, rejecting", "err", err)
		answer.OK, answer.ErrorMessage = false, i18n.T(lang, "hub.pc_temporary")
	case !dec.Ok:
		reason := "payload_invalid"
		if dec.Reason != nil {
			reason = *dec.Reason
		}
		h.log.Info("pre-checkout rejected", "reason", reason)
		msg := i18n.T(lang, "hub.pc_"+reason)
		if strings.HasPrefix(msg, "hub.") { // причина, которой бот ещё не знает
			msg = i18n.T(lang, "hub.pc_payload_invalid")
		}
		answer.OK, answer.ErrorMessage = false, msg
	}
	// Ответ отправляем независимо от отмены контекста обработки, но не дольше оставшегося бюджета.
	ansCtx, cancelAns := context.WithTimeout(context.WithoutCancel(ctx), preCheckoutAnswerBudget)
	defer cancelAns()
	if _, err := h.tg.AnswerPreCheckoutQuery(ansCtx, answer); err != nil {
		h.log.Error("answerPreCheckoutQuery failed", "err", err)
	}
}

// ---------- успешная оплата ----------

func paymentRequest(sp *models.SuccessfulPayment) apiclient.SuccessfulPaymentRequest {
	req := apiclient.SuccessfulPaymentRequest{
		InvoicePayload:          sp.InvoicePayload,
		Currency:                sp.Currency,
		TotalAmount:             int64(sp.TotalAmount),
		TelegramPaymentChargeId: sp.TelegramPaymentChargeID,
	}
	if sp.ProviderPaymentChargeID != "" {
		req.ProviderPaymentChargeId = &sp.ProviderPaymentChargeID
	}
	if sp.SubscriptionExpirationDate > 0 {
		exp := int64(sp.SubscriptionExpirationDate)
		req.SubscriptionExpirationDate = &exp
	}
	if sp.IsRecurring {
		req.IsRecurring = &sp.IsRecurring
	}
	if sp.IsFirstRecurring {
		req.IsFirstRecurring = &sp.IsFirstRecurring
	}
	return req
}

// onSuccessfulPayment записывает платёж в API (идемпотентно по charge id) и сообщает пользователю результат.
// Это единственное место, где платёж превращается в доступ; другие боты платежи не принимают.
func (h *Hub) onSuccessfulPayment(ctx context.Context, m *models.Message) {
	s := botmw.SessionFrom(ctx)
	if s == nil {
		return
	}
	req := paymentRequest(m.SuccessfulPayment)
	rec, err := h.api.RecordPayment(ctx, req)
	switch {
	case err == nil:
		h.announcePayment(ctx, s.ChatID, s.Lang, rec)
	case apiclient.IsCode(err, "payment_invalid"), apiclient.IsCode(err, "conflict"):
		// Деньги списаны, но платёж не сопоставился: API сохранил его для ручного разбора.
		h.log.Error("PAYMENT NEEDS MANUAL REVIEW", "request_id", s.RequestID, "charge_id", req.TelegramPaymentChargeId, "err", err)
		h.notify(ctx, s.ChatID, simpleView(i18n.T(s.Lang, "hub.paid_manual"), toMenu(s.Lang)))
	default:
		// API недоступен: платёж не должен пропасть. В очередь на повтор, пользователю сообщаем, что активация чуть позже.
		h.log.Error("recording payment failed, queued for retry", "request_id", s.RequestID, "charge_id", req.TelegramPaymentChargeId, "err", err)
		pend := PendingPayment{UserID: s.TelegramID, ChatID: s.ChatID, Lang: s.Lang, Req: req}
		if pushErr := h.pending.Push(ctx, pend); pushErr != nil {
			h.log.Error("PAYMENT NOT RECORDED AND NOT QUEUED", "charge_id", req.TelegramPaymentChargeId, "amount", req.TotalAmount, "push_err", pushErr)
		}
		h.notify(ctx, s.ChatID, simpleView(i18n.T(s.Lang, "hub.paid_pending"), toMenu(s.Lang)))
	}
}

// announcePayment сообщает результат: подписка оформлена, продлена или выдана разово (на дубликате текст тот же).
func (h *Hub) announcePayment(ctx context.Context, chatID int64, lang string, rec *apiclient.RecordedPayment) {
	text := i18n.T(lang, "hub.paid_pending")
	if sub := rec.Subscription; sub != nil {
		date := ""
		if sub.EndsAt != nil {
			date = formatDate(lang, *sub.EndsAt, h.timezone(ctx))
		}
		switch {
		case sub.EndsAt == nil:
			text = i18n.T(lang, "hub.paid_forever")
		case rec.Renewal:
			text = i18n.T(lang, "hub.paid_renewed", "date", date)
		case sub.AutoRenew:
			text = i18n.T(lang, "hub.paid_first", "date", date)
		default:
			text = i18n.T(lang, "hub.paid_once", "date", date)
		}
	}
	h.notify(ctx, chatID, View{Text: text, Rows: [][]Button{row(btn(i18n.T(lang, "hub.btn_plan"), actPlan)), toMenu(lang)}})
}

// runPending повторяет платежи, которые не удалось записать сразу. Идемпотентность записи в API делает повторы безопасными.
func (h *Hub) runPending(ctx context.Context, every time.Duration) {
	for {
		select {
		case <-time.After(every):
		case <-ctx.Done():
			return
		}
		h.retryPending(ctx)
	}
}

func (h *Hub) retryPending(ctx context.Context) {
	for {
		p, err := h.pending.Pop(ctx)
		if err != nil {
			h.log.Error("pending payments queue", "err", err)
			return
		}
		if p == nil {
			return
		}
		callCtx, lang := apiclient.WithUser(ctx, p.UserID), i18n.Lang(p.Lang)
		rec, err := h.api.RecordPayment(callCtx, p.Req)
		switch {
		case err == nil:
			h.announcePayment(callCtx, p.ChatID, lang, rec)
		case apiclient.IsCode(err, "payment_invalid"), apiclient.IsCode(err, "conflict"):
			h.log.Error("PAYMENT NEEDS MANUAL REVIEW", "charge_id", p.Req.TelegramPaymentChargeId, "err", err)
			h.notify(callCtx, p.ChatID, simpleView(i18n.T(lang, "hub.paid_manual"), nil))
		default:
			p.Attempts++
			if p.Attempts >= maxPendingAttempts {
				h.log.Error("PAYMENT DROPPED AFTER MANY RETRIES", "charge_id", p.Req.TelegramPaymentChargeId, "err", err)
				continue
			}
			if pushErr := h.pending.Push(ctx, *p); pushErr != nil {
				h.log.Error("PAYMENT LOST: cannot requeue", "charge_id", p.Req.TelegramPaymentChargeId, "push_err", pushErr)
			}
			return // API ещё недоступен: подождём следующего тика
		}
	}
}

// ---------- подписка: апдейты Telegram, отмена и возобновление ----------

// onSubscription — апдейт `subscription` от Telegram: пользователь отменил или возобновил подписку у себя в Telegram,
// либо очередное списание не прошло. Фиксируем в API (идемпотентно).
func (h *Hub) onSubscription(ctx context.Context, u *models.BotSubscriptionUpdated) {
	ctx = apiclient.WithUser(ctx, u.User.ID)
	lang := langOf(ctx)
	var autoRenew bool
	var reason string
	switch u.State {
	case models.BotSubscriptionStateCanceled:
		autoRenew, reason = false, "telegram"
	case models.BotSubscriptionStateFailed:
		autoRenew, reason = false, "renewal_failed"
	case models.BotSubscriptionStateActive:
		autoRenew, reason = true, "telegram"
	default:
		return
	}
	if _, err := h.api.SetAutoRenew(ctx, autoRenew, reason); err != nil {
		if !apiclient.IsCode(err, "not_found") { // подписки у нас нет — фиксировать нечего
			h.log.Error("subscription update was not recorded", "state", string(u.State), "err", err)
		}
		return
	}
	if u.State == models.BotSubscriptionStateFailed {
		h.notify(ctx, u.User.ID, simpleView(i18n.T(lang, "hub.sub_failed"), toMenu(lang)))
	}
}

// changeAutoRenew отменяет или возобновляет автопродление: сначала Telegram (editUserStarSubscription), и только после
// успеха фиксируем в API. Документация не уточняет, какой charge id принимает Telegram (первый или любой), поэтому
// API отдаёт все, а бот пробует от нового к старому.
func (h *Hub) changeAutoRenew(ctx context.Context, s *botmw.Session, cancel bool) error {
	sub, err := h.api.PaymentSubscription(ctx)
	if err != nil {
		return err
	}
	var last error
	done := false
	for _, charge := range sub.ChargeIds {
		_, tgErr := h.tg.EditUserStarSubscription(ctx, &bot.EditUserStarSubscriptionParams{
			UserID: s.TelegramID, TelegramPaymentChargeID: charge, IsCanceled: cancel,
		})
		if tgErr == nil {
			done = true
			break
		}
		last = tgErr
		h.log.Warn("editUserStarSubscription failed for a charge id, trying the next", "request_id", s.RequestID, "err", tgErr)
	}
	if !done {
		if last == nil {
			last = errors.New("subscription has no charge ids")
		}
		return last
	}
	_, err = h.api.SetAutoRenew(ctx, !cancel, "user")
	return err
}

func (h *Hub) cancelAutoRenew(ctx context.Context, s *botmw.Session, msgID int, confirmed bool) string {
	lang := s.Lang
	if !confirmed {
		sub, err := h.api.PaymentSubscription(ctx)
		if err != nil {
			h.subscriptionError(ctx, s, msgID, err)
			return ""
		}
		date := ""
		if sub.Subscription.EndsAt != nil {
			date = formatDate(lang, *sub.Subscription.EndsAt, h.timezone(ctx))
		}
		h.show(ctx, s, msgID, cancelConfirmView(lang, date))
		return ""
	}
	if err := h.changeAutoRenew(ctx, s, true); err != nil {
		h.subscriptionError(ctx, s, msgID, err)
		return ""
	}
	h.showPlan(ctx, s, msgID)
	return i18n.T(lang, "hub.cancel_done")
}

func (h *Hub) resumeAutoRenew(ctx context.Context, s *botmw.Session, msgID int) string {
	if err := h.changeAutoRenew(ctx, s, false); err != nil {
		h.subscriptionError(ctx, s, msgID, err)
		return ""
	}
	h.showPlan(ctx, s, msgID)
	return i18n.T(s.Lang, "hub.resume_done")
}

func (h *Hub) subscriptionError(ctx context.Context, s *botmw.Session, msgID int, err error) {
	key := "hub.sub_change_err"
	if apiclient.IsCode(err, "not_found") {
		key = "hub.no_sub"
	} else {
		h.log.Error("auto-renew change failed", "request_id", s.RequestID, "err", err)
	}
	h.show(ctx, s, msgID, simpleView(i18n.T(s.Lang, key), backTo(s.Lang, actPlan)))
}

// ---------- возвраты (только администраторы) ----------

// cmdRefund: `/refund <charge_id>`. Сначала Telegram возвращает Stars, затем возврат фиксируется в API (платёж и подписка).
// Если Telegram уже вернул платёж раньше, всё равно фиксируем возврат в API: регистрация идемпотентна.
func (h *Hub) cmdRefund(ctx context.Context, s *botmw.Session, chargeID string) {
	if !h.cfg.isAdmin(s.TelegramID) {
		h.send(ctx, s.ChatID, h.menu(ctx, s.Lang, "")) // обычному пользователю команда неизвестна
		return
	}
	lang := s.Lang
	if chargeID == "" {
		h.send(ctx, s.ChatID, simpleView(i18n.T(lang, "hub.refund_usage"), nil))
		return
	}
	pay, err := h.api.PaymentByCharge(ctx, chargeID)
	if err != nil {
		key := "hub.err_generic"
		if apiclient.IsCode(err, "not_found") {
			key = "hub.refund_not_found"
		}
		h.send(ctx, s.ChatID, simpleView(i18n.T(lang, key), nil))
		return
	}
	if pay.Status == "refunded" {
		h.send(ctx, s.ChatID, simpleView(i18n.T(lang, "hub.refund_already"), nil))
		return
	}
	if pay.TelegramId == nil {
		h.send(ctx, s.ChatID, simpleView(i18n.T(lang, "hub.refund_not_found"), nil))
		return
	}
	if _, err := h.tg.RefundStarPayment(ctx, &bot.RefundStarPaymentParams{UserID: *pay.TelegramId, TelegramPaymentChargeID: chargeID}); err != nil &&
		!strings.Contains(strings.ToLower(err.Error()), "already") {
		h.log.Error("refundStarPayment failed", "request_id", s.RequestID, "err", err)
		h.send(ctx, s.ChatID, simpleView(i18n.T(lang, "hub.refund_tg_failed", "error", err.Error()), nil))
		return
	}
	if _, err := h.api.Refund(ctx, chargeID, "admin"); err != nil {
		h.log.Error("REFUND NOT REGISTERED after Telegram refund", "charge_id", chargeID, "err", err)
		h.send(ctx, s.ChatID, simpleView(i18n.T(lang, "hub.refund_api_fail", "id", chargeID), nil))
		return
	}
	h.send(ctx, s.ChatID, simpleView(i18n.T(lang, "hub.refund_done"), nil))
}
