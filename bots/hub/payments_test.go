package main

import (
	"errors"
	"strings"
	"testing"
	"time"
	"unicode/utf8"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

func invoiceFixture() *apiclient.Invoice {
	return &apiclient.Invoice{
		PlanCode: "pro", PlanName: "Pro", Mode: "subscription", Amount: 299, Currency: "XTR",
		PeriodDays: p(int32(30)), SubscriptionPeriod: p(int64(2592000)), Payload: "v1.s.1.pro.299.1800000000.mac",
	}
}

// ---------- счёт ----------

func TestBuyCreatesASubscriptionInvoiceLinkFromServerData(t *testing.T) {
	h := newTestHub()
	h.api.invoice = invoiceFixture()
	h.dispatch(h.ctx(), cbUpdate("buy:pro", 12))

	if h.api.called("CreateInvoice:pro") != 1 || len(h.tg.links) != 1 {
		t.Fatalf("api=%v links=%d", h.api.calls, len(h.tg.links))
	}
	l := h.tg.links[0]
	if l.Currency != "XTR" || l.ProviderToken != "" {
		t.Errorf("Stars: валюта XTR и пустой provider_token: %+v", l)
	}
	if l.Payload != "v1.s.1.pro.299.1800000000.mac" {
		t.Errorf("payload должен приходить от сервера как есть: %q", l.Payload)
	}
	if len(l.Prices) != 1 || l.Prices[0].Amount != 299 {
		t.Errorf("ровно одна позиция с ценой сервера: %+v", l.Prices)
	}
	if l.SubscriptionPeriod != 2592000 {
		t.Errorf("subscription_period = %d", l.SubscriptionPeriod)
	}
	if utf8.RuneCountInString(l.Title) > 32 || utf8.RuneCountInString(l.Description) > 255 || l.Title == "" {
		t.Errorf("ограничения Telegram: title %d, description %d", utf8.RuneCountInString(l.Title), utf8.RuneCountInString(l.Description))
	}
	if !hasURLButton(h.tg.lastMarkup(), "https://t.me/$invoice-link") || len(h.tg.edits) != 1 || h.tg.edits[0].MessageID != 12 {
		t.Errorf("кнопка оплаты и правка того же сообщения: %+v", h.tg.edits)
	}
}

func TestOneTimeInvoiceHasNoSubscriptionPeriod(t *testing.T) {
	h := newTestHub()
	inv := invoiceFixture()
	inv.SubscriptionPeriod, inv.Mode = nil, "one_time"
	h.api.invoice = inv
	h.dispatch(h.ctx(), cbUpdate("buy:pro", 1))
	if h.tg.links[0].SubscriptionPeriod != 0 {
		t.Errorf("у разовой покупки subscription_period не задаётся: %d", h.tg.links[0].SubscriptionPeriod)
	}
}

func TestBuyErrorsAreExplainedAndNothingIsCharged(t *testing.T) {
	cases := []struct {
		name string
		err  error
		want string
	}{
		{"уже подписан", problem("already_subscribed"), "Подписка уже оформлена"},
		{"нет тарифа", problem("not_found"), "тариф сейчас недоступен"},
		{"прочее", errNet, "Не удалось создать счёт"},
	}
	for _, c := range cases {
		h := newTestHub()
		h.api.invoiceErr = c.err
		h.dispatch(h.ctx(), cbUpdate("buy:pro", 1))
		if !strings.Contains(h.tg.lastText(), c.want) || len(h.tg.links) != 0 {
			t.Errorf("%s: текст %q, ссылок %d", c.name, h.tg.lastText(), len(h.tg.links))
		}
	}
	// Telegram не создал ссылку
	h := newTestHub()
	h.api.invoice = invoiceFixture()
	h.tg.linkErr = errors.New("telegram is down")
	h.dispatch(h.ctx(), cbUpdate("buy:pro", 1))
	if !strings.Contains(h.tg.lastText(), "Не удалось создать счёт") {
		t.Errorf("%q", h.tg.lastText())
	}
}

// ---------- pre-checkout ----------

func preCheckoutUpdate() *models.Update {
	return &models.Update{PreCheckoutQuery: &models.PreCheckoutQuery{
		ID: "pcq-1", From: &models.User{ID: testUser, LanguageCode: "ru"}, Currency: "XTR", TotalAmount: 299, InvoicePayload: "payload-1",
	}}
}

func TestPreCheckoutApprovedByTheAPIIsAnsweredOK(t *testing.T) {
	h := newTestHub()
	h.api.preDec = &apiclient.PreCheckoutDecision{Ok: true}
	h.dispatch(h.ctx(), preCheckoutUpdate())

	if len(h.tg.preAnswer) != 1 || !h.tg.preAnswer[0].OK || h.tg.preAnswer[0].PreCheckoutQueryID != "pcq-1" {
		t.Fatalf("ответ: %+v", h.tg.preAnswer)
	}
	req := h.api.preReqs[0]
	if req.Payload != "payload-1" || req.Currency != "XTR" || req.TotalAmount != 299 {
		t.Errorf("в API должны уйти данные запроса Telegram: %+v", req)
	}
	if h.api.users[0] != testUser {
		t.Errorf("API вызывается от имени плательщика: %d", h.api.users[0])
	}
}

func TestPreCheckoutRejectionsExplainTheReasonInRussian(t *testing.T) {
	reasons := []string{"payload_invalid", "user_mismatch", "plan_unavailable", "currency_mismatch", "amount_mismatch", "payload_expired", "price_changed", "already_subscribed", "some_new_reason"}
	for _, reason := range reasons {
		h := newTestHub()
		h.api.preDec = &apiclient.PreCheckoutDecision{Ok: false, Reason: p(reason)}
		h.dispatch(h.ctx(), preCheckoutUpdate())
		a := h.tg.preAnswer[0]
		if a.OK || a.ErrorMessage == "" || strings.HasPrefix(a.ErrorMessage, "hub.") {
			t.Errorf("%s: %+v", reason, a)
		}
		if len([]rune(a.ErrorMessage)) > 200 {
			t.Errorf("%s: error_message длиннее 200 символов (лимит Telegram)", reason)
		}
	}
}

func TestPreCheckoutRejectsWhenTheAPIFailsAndNeverCharges(t *testing.T) {
	h := newTestHub()
	h.api.preErr = errNet
	h.dispatch(h.ctx(), preCheckoutUpdate())
	a := h.tg.preAnswer[0]
	if a.OK || !strings.Contains(a.ErrorMessage, "деньги не списаны") {
		t.Errorf("при ошибке API платёж должен отклоняться понятным сообщением: %+v", a)
	}
}

func TestPreCheckoutAlwaysAnswersWithinTelegramsTenSeconds(t *testing.T) {
	prev := preCheckoutAPIBudget
	preCheckoutAPIBudget = 80 * time.Millisecond
	defer func() { preCheckoutAPIBudget = prev }()

	h := newTestHub()
	h.api.preBlock = true // API «завис»
	done := make(chan struct{})
	go func() { h.dispatch(h.ctx(), preCheckoutUpdate()); close(done) }()
	select {
	case <-done:
	case <-time.After(2 * time.Second):
		t.Fatal("бот завис вместе с API: на pre_checkout_query нужно ответить в срок")
	}
	if len(h.tg.preAnswer) != 1 || h.tg.preAnswer[0].OK {
		t.Errorf("ответ при зависшем API: %+v", h.tg.preAnswer)
	}
	if prev > 7*time.Second {
		t.Errorf("бюджет на API %v оставляет мало времени из 10 секунд Telegram", prev)
	}
}

// ---------- успешная оплата ----------

func successfulPaymentUpdate(sp models.SuccessfulPayment) *models.Update {
	return &models.Update{Message: &models.Message{From: &models.User{ID: testUser}, Chat: models.Chat{ID: testUser, Type: models.ChatTypePrivate}, SuccessfulPayment: &sp}}
}

func firstPayment() models.SuccessfulPayment {
	return models.SuccessfulPayment{
		Currency: "XTR", TotalAmount: 299, InvoicePayload: "payload-1", TelegramPaymentChargeID: "ch-1", ProviderPaymentChargeID: "prov-1",
		IsRecurring: true, IsFirstRecurring: true, SubscriptionExpirationDate: 1780000000,
	}
}

func recordedFixture(renewal, duplicate bool) *apiclient.RecordedPayment {
	ends := time.Date(2026, 3, 1, 12, 0, 0, 0, time.UTC)
	return &apiclient.RecordedPayment{PaymentId: 5, Duplicate: duplicate, Renewal: renewal,
		Subscription: &apiclient.SubscriptionInfo{Id: 3, PlanCode: "pro", Status: "active", AutoRenew: true, EndsAt: &ends}}
}

func TestFirstPaymentIsRecordedWithEveryTelegramFieldAndConfirmed(t *testing.T) {
	h := newTestHub()
	h.api.recorded = recordedFixture(false, false)
	h.dispatch(h.ctx(), successfulPaymentUpdate(firstPayment()))

	req := h.api.recordedReq[0]
	if req.TelegramPaymentChargeId != "ch-1" || req.InvoicePayload != "payload-1" || req.TotalAmount != 299 || req.Currency != "XTR" {
		t.Errorf("поля платежа: %+v", req)
	}
	if req.ProviderPaymentChargeId == nil || *req.ProviderPaymentChargeId != "prov-1" || req.SubscriptionExpirationDate == nil || *req.SubscriptionExpirationDate != 1780000000 {
		t.Errorf("provider id и дата окончания: %+v", req)
	}
	if req.IsFirstRecurring == nil || !*req.IsFirstRecurring || req.IsRecurring == nil || !*req.IsRecurring {
		t.Errorf("флаги рекуррентности: %+v", req)
	}
	text := h.tg.lastText()
	if !strings.Contains(text, "Pro активирован до 01.03.2026") || !strings.Contains(text, "Автопродление включено") {
		t.Errorf("подтверждение: %q", text)
	}
	if !hasButton(h.tg.lastMarkup(), "plan") {
		t.Error("в подтверждении нет перехода к тарифу")
	}
	if h.pending.Len() != 0 {
		t.Error("успешная запись не должна попадать в очередь повторов")
	}
}

func TestRenewalAndOneTimeAndPerpetualMessages(t *testing.T) {
	// продление автоплатежом
	h := newTestHub()
	h.api.recorded = recordedFixture(true, false)
	renewal := firstPayment()
	renewal.IsFirstRecurring = false
	h.dispatch(h.ctx(), successfulPaymentUpdate(renewal))
	if !strings.Contains(h.tg.lastText(), "Подписка продлена до 01.03.2026") {
		t.Errorf("продление: %q", h.tg.lastText())
	}
	if req := h.api.recordedReq[0]; req.IsFirstRecurring != nil || req.IsRecurring == nil || !*req.IsRecurring {
		t.Errorf("у продления is_recurring без is_first_recurring: %+v", req)
	}

	// разовая покупка
	h = newTestHub()
	rec := recordedFixture(false, false)
	rec.Subscription.AutoRenew = false
	h.api.recorded = rec
	once := models.SuccessfulPayment{Currency: "XTR", TotalAmount: 299, InvoicePayload: "p", TelegramPaymentChargeID: "ch-9"}
	h.dispatch(h.ctx(), successfulPaymentUpdate(once))
	if !strings.Contains(h.tg.lastText(), "Pro активирован до 01.03.2026") || strings.Contains(h.tg.lastText(), "Автопродление") {
		t.Errorf("разовая: %q", h.tg.lastText())
	}
	if req := h.api.recordedReq[0]; req.IsRecurring != nil || req.SubscriptionExpirationDate != nil || req.ProviderPaymentChargeId != nil {
		t.Errorf("пустые поля не должны уходить: %+v", req)
	}

	// бессрочная
	h = newTestHub()
	rec = recordedFixture(false, false)
	rec.Subscription.EndsAt = nil
	h.api.recorded = rec
	h.dispatch(h.ctx(), successfulPaymentUpdate(once))
	if !strings.Contains(h.tg.lastText(), "без срока") {
		t.Errorf("бессрочная: %q", h.tg.lastText())
	}
}

func TestRedeliveredPaymentUpdateIsSafe(t *testing.T) {
	h := newTestHub()
	h.api.recorded = recordedFixture(false, false)
	h.dispatch(h.ctx(), successfulPaymentUpdate(firstPayment()))
	h.api.recorded = recordedFixture(false, true) // API: Duplicate = true
	h.dispatch(h.ctx(), successfulPaymentUpdate(firstPayment()))

	if len(h.api.recordedReq) != 2 || h.api.recordedReq[0].TelegramPaymentChargeId != h.api.recordedReq[1].TelegramPaymentChargeId {
		t.Fatalf("оба раза в API уходит один и тот же charge id (дедупликация на стороне API): %+v", h.api.recordedReq)
	}
	if len(h.tg.sent) != 2 || !strings.Contains(h.tg.sent[1].Text, "Pro активирован до 01.03.2026") {
		t.Errorf("повтор показывает ту же информацию о подписке: %+v", h.tg.sent)
	}
	if h.pending.Len() != 0 {
		t.Error("дубликат не должен ставиться в очередь")
	}
}

func TestPaymentTheAPICannotMatchIsReportedForManualReview(t *testing.T) {
	for _, code := range []string{"payment_invalid", "conflict"} {
		h := newTestHub()
		h.api.recordErr = problem(code)
		h.dispatch(h.ctx(), successfulPaymentUpdate(firstPayment()))
		if !strings.Contains(h.tg.lastText(), "/paysupport") {
			t.Errorf("%s: пользователь должен знать, куда обратиться: %q", code, h.tg.lastText())
		}
		if h.pending.Len() != 0 {
			t.Errorf("%s: повторять бесполезно, платёж уже сохранён API для разбора", code)
		}
	}
}

func TestPaymentIsNotLostWhenTheAPIIsDown(t *testing.T) {
	h := newTestHub()
	h.api.recordErr = errNet
	h.dispatch(h.ctx(), successfulPaymentUpdate(firstPayment()))

	if h.pending.Len() != 1 || !strings.Contains(h.tg.lastText(), "активируется в ближайшие минуты") {
		t.Fatalf("pending=%d text=%q", h.pending.Len(), h.tg.lastText())
	}
	// пока API лежит, повтор оставляет платёж в очереди
	h.retryPending(h.ctx())
	if h.pending.Len() != 1 {
		t.Fatalf("при недоступном API платёж должен остаться в очереди: %d", h.pending.Len())
	}
	if h.pending.items[0].Attempts != 1 {
		t.Errorf("счётчик попыток: %d", h.pending.items[0].Attempts)
	}

	// API ожил: платёж записан, очередь пуста, пользователь уведомлён
	h.api.recordErr = nil
	h.api.recorded = recordedFixture(false, false)
	h.retryPending(h.ctx())
	if h.pending.Len() != 0 {
		t.Fatalf("очередь не пуста: %d", h.pending.Len())
	}
	if !strings.Contains(h.tg.lastText(), "Pro активирован до 01.03.2026") {
		t.Errorf("уведомление после повтора: %q", h.tg.lastText())
	}
	for _, r := range h.api.recordedReq {
		if r.TelegramPaymentChargeId != "ch-1" {
			t.Errorf("повторы идут с тем же charge id: %+v", r)
		}
	}
	if h.api.users[len(h.api.users)-1] != testUser {
		t.Error("повторная запись идёт от имени плательщика")
	}
}

// ---------- апдейты подписки от Telegram ----------

func subscriptionUpdate(state models.BotSubscriptionState) *models.Update {
	return &models.Update{Subscription: &models.BotSubscriptionUpdated{User: models.User{ID: testUser, LanguageCode: "ru"}, InvoicePayload: "p", State: state}}
}

func TestTelegramSubscriptionUpdatesAreMirroredIntoTheAPI(t *testing.T) {
	cases := []struct {
		state      models.BotSubscriptionState
		wantAuto   bool
		wantReason string
		notifies   bool
	}{
		{models.BotSubscriptionStateCanceled, false, "telegram", false},
		{models.BotSubscriptionStateActive, true, "telegram", false},
		{models.BotSubscriptionStateFailed, false, "renewal_failed", true},
	}
	for _, c := range cases {
		h := newTestHub()
		h.dispatch(h.ctx(), subscriptionUpdate(c.state))
		if len(h.api.autoRenew) != 1 || h.api.autoRenew[0] != (autoRenewCall{c.wantAuto, c.wantReason}) {
			t.Errorf("%s: %+v", c.state, h.api.autoRenew)
		}
		if h.api.users[0] != testUser {
			t.Errorf("%s: API вызывается от имени пользователя апдейта", c.state)
		}
		if (len(h.tg.sent) == 1) != c.notifies || c.notifies && !strings.Contains(h.tg.sent[0].Text, "баланс Stars") {
			t.Errorf("%s: уведомления: %+v", c.state, h.tg.sent)
		}
	}
	// у пользователя нет платной подписки в системе: тихо игнорируем
	h := newTestHub()
	h.api.autoRenewErr = problem("not_found")
	h.dispatch(h.ctx(), subscriptionUpdate(models.BotSubscriptionStateCanceled))
	if len(h.tg.sent) != 0 {
		t.Error("ошибка not_found не должна ничего показывать")
	}
}

// ---------- отмена и возобновление ----------

func paySubFixture(charges ...string) *apiclient.PaymentSubscription {
	ends := time.Date(2026, 3, 1, 12, 0, 0, 0, time.UTC)
	return &apiclient.PaymentSubscription{ChargeIds: charges, Subscription: apiclient.SubscriptionInfo{Id: 3, AutoRenew: true, EndsAt: &ends}}
}

func TestCancelAsksForConfirmationBeforeTouchingTelegram(t *testing.T) {
	h := newTestHub()
	h.api.paySub = paySubFixture("ch-2", "ch-1")
	h.dispatch(h.ctx(), cbUpdate("cancel", 7))

	if !strings.Contains(h.tg.lastText(), "Pro сохранится до 01.03.2026") || !hasButton(h.tg.lastMarkup(), "cancel:y") {
		t.Errorf("подтверждение: %q", h.tg.lastText())
	}
	if len(h.tg.subEdits) != 0 || len(h.api.autoRenew) != 0 {
		t.Error("до подтверждения ни Telegram, ни API не меняются")
	}
}

func TestConfirmedCancelTriesChargeIdsNewestFirstAndOnlyThenUpdatesTheAPI(t *testing.T) {
	h := newTestHub()
	h.api.paySub = paySubFixture("ch-2", "ch-1")
	h.api.ent = *proEnt(false)
	// Telegram не принимает последний charge id, но принимает первый: документация не уточняет, какой из них годится
	h.tg.subEditErrs["ch-2"] = errors.New("Bad Request: wrong charge id")
	h.dispatch(h.ctx(), cbUpdate("cancel:y", 7))

	if len(h.tg.subEdits) != 2 || h.tg.subEdits[0].TelegramPaymentChargeID != "ch-2" || h.tg.subEdits[1].TelegramPaymentChargeID != "ch-1" {
		t.Fatalf("порядок попыток: %+v", h.tg.subEdits)
	}
	for _, e := range h.tg.subEdits {
		if !e.IsCanceled || e.UserID != testUser {
			t.Errorf("параметры: %+v", e)
		}
	}
	if len(h.api.autoRenew) != 1 || h.api.autoRenew[0] != (autoRenewCall{false, "user"}) {
		t.Errorf("API: %+v", h.api.autoRenew)
	}
	if h.tg.answers[len(h.tg.answers)-1].Text != "Автопродление отключено." {
		t.Errorf("тост: %+v", h.tg.answers)
	}
}

func TestCancelIsNotRecordedWhenTelegramRejectsEveryChargeId(t *testing.T) {
	h := newTestHub()
	h.api.paySub = paySubFixture("ch-2", "ch-1")
	h.tg.subEditErrs["ch-2"] = errors.New("nope")
	h.tg.subEditErrs["ch-1"] = errors.New("nope")
	h.dispatch(h.ctx(), cbUpdate("cancel:y", 7))
	if len(h.api.autoRenew) != 0 {
		t.Error("если Telegram отказал, в API автопродление не отключается (иначе рассинхрон)")
	}
	if !strings.Contains(h.tg.lastText(), "Не удалось изменить автопродление") {
		t.Errorf("%q", h.tg.lastText())
	}
}

func TestCancelWithoutAPaidSubscriptionExplains(t *testing.T) {
	h := newTestHub()
	h.api.paySubErr = problem("not_found")
	h.dispatch(h.ctx(), cbUpdate("cancel", 7))
	if !strings.Contains(h.tg.lastText(), "Нет активной платной подписки") {
		t.Errorf("%q", h.tg.lastText())
	}
}

func TestResumeReEnablesInTelegramThenInTheAPI(t *testing.T) {
	h := newTestHub()
	h.api.paySub = paySubFixture("ch-1")
	h.dispatch(h.ctx(), cbUpdate("resume", 7))
	if len(h.tg.subEdits) != 1 || h.tg.subEdits[0].IsCanceled {
		t.Fatalf("возобновление: is_canceled = false: %+v", h.tg.subEdits)
	}
	if len(h.api.autoRenew) != 1 || h.api.autoRenew[0] != (autoRenewCall{true, "user"}) {
		t.Errorf("API: %+v", h.api.autoRenew)
	}
}

// ---------- возвраты ----------

func TestRefundIsAdminOnly(t *testing.T) {
	h := newTestHub()
	h.dispatch(h.ctx(), msgUpdate("/refund ch-1", testUser)) // testUser не администратор
	if len(h.tg.refunds) != 0 || h.api.called("PaymentByCharge") != 0 {
		t.Fatal("обычный пользователь не может возвращать платежи")
	}
	if !strings.Contains(h.tg.lastText(), "Хаб аниме-ботов") {
		t.Errorf("для обычного пользователя команда неизвестна: %q", h.tg.lastText())
	}
}

func TestRefundRunsTelegramRefundThenRegistersItInTheAPI(t *testing.T) {
	h := newTestHub()
	h.api.lookup = &apiclient.PaymentLookup{PaymentId: 5, TelegramId: p(int64(4242)), Status: "paid"}
	s := h.session()
	s.TelegramID, s.ChatID = 900, 900
	ctx := h.ctxFor(s)
	h.dispatch(ctx, msgUpdate("/refund ch-1", 900))

	if len(h.tg.refunds) != 1 || h.tg.refunds[0].UserID != 4242 || h.tg.refunds[0].TelegramPaymentChargeID != "ch-1" {
		t.Fatalf("Telegram: возврат плательщику, а не администратору: %+v", h.tg.refunds)
	}
	if len(h.api.refunds) != 1 || h.api.refunds[0] != "ch-1" {
		t.Errorf("API: %+v", h.api.refunds)
	}
	if !strings.Contains(h.tg.lastText(), "Возврат выполнен") {
		t.Errorf("%q", h.tg.lastText())
	}
}

func TestRefundEdgeCases(t *testing.T) {
	admin := func(h *testHub) *testHub { return h }
	run := func(h *testHub, text string) {
		s := h.session()
		s.TelegramID, s.ChatID = 900, 900
		h.dispatch(h.ctxFor(s), msgUpdate(text, 900))
	}

	// без аргумента
	h := admin(newTestHub())
	run(h, "/refund")
	if !strings.Contains(h.tg.lastText(), "/refund <charge_id>") {
		t.Errorf("usage: %q", h.tg.lastText())
	}
	// платёж не найден
	h = newTestHub()
	h.api.lookupErr = problem("not_found")
	run(h, "/refund ghost")
	if !strings.Contains(h.tg.lastText(), "Платёж не найден") || len(h.tg.refunds) != 0 {
		t.Errorf("не найден: %q", h.tg.lastText())
	}
	// уже возвращён: ни Telegram, ни API
	h = newTestHub()
	h.api.lookup = &apiclient.PaymentLookup{TelegramId: p(int64(1)), Status: "refunded"}
	run(h, "/refund ch-1")
	if !strings.Contains(h.tg.lastText(), "уже возвращён") || len(h.tg.refunds) != 0 || len(h.api.refunds) != 0 {
		t.Errorf("уже возвращён: %q", h.tg.lastText())
	}
	// Telegram отказал: в API возврат не фиксируется
	h = newTestHub()
	h.api.lookup = &apiclient.PaymentLookup{TelegramId: p(int64(1)), Status: "paid"}
	h.tg.refundErr = errors.New("Bad Request: not enough stars")
	run(h, "/refund ch-1")
	if len(h.api.refunds) != 0 || !strings.Contains(h.tg.lastText(), "Telegram отклонил возврат") {
		t.Errorf("отказ Telegram: %q", h.tg.lastText())
	}
	// Telegram уже вернул раньше (повторная команда): всё равно фиксируем в API
	h = newTestHub()
	h.api.lookup = &apiclient.PaymentLookup{TelegramId: p(int64(1)), Status: "paid"}
	h.tg.refundErr = errors.New("Bad Request: CHARGE_ALREADY_REFUNDED")
	run(h, "/refund ch-1")
	if len(h.api.refunds) != 1 || !strings.Contains(h.tg.lastText(), "Возврат выполнен") {
		t.Errorf("повтор после частичного сбоя: %q", h.tg.lastText())
	}
	// API не принял после успешного Telegram: администратору подсказывают повторить
	h = newTestHub()
	h.api.lookup = &apiclient.PaymentLookup{TelegramId: p(int64(1)), Status: "paid"}
	h.api.refundErr = errNet
	run(h, "/refund ch-1")
	if !strings.Contains(h.tg.lastText(), "Повторите: /refund ch-1") {
		t.Errorf("подсказка: %q", h.tg.lastText())
	}
}

// ---------- платежи обрабатывает только хаб ----------

func TestOnlyTheHubRoutesPaymentUpdates(t *testing.T) {
	// Хаб: successful_payment не превращается в меню или «Не понял», а идёт в запись платежа.
	h := newTestHub()
	h.api.recorded = recordedFixture(false, false)
	h.dispatch(h.ctx(), successfulPaymentUpdate(firstPayment()))
	if h.api.called("RecordPayment") != 1 {
		t.Errorf("платёж не записан: %v", h.api.calls)
	}
}
