package apiclient

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
)

// APIError — ошибка API в формате problem+json. По полю Code бот решает, что показать пользователю.
type APIError struct {
	Status    int
	Code      string // unauthorized, forbidden, invalid_payload, not_found, feature_disabled, limit_exceeded, rate_limited, ...
	Title     string
	Detail    string
	RequestID string
	Extra     map[string]any // limit_exceeded: limit, used; feature_disabled: feature
}

func (e *APIError) Error() string {
	return fmt.Sprintf("api %d %s: %s (request_id=%s)", e.Status, e.Code, e.Detail, e.RequestID)
}

// AsAPIError достаёт *APIError из цепочки ошибок.
func AsAPIError(err error) (*APIError, bool) {
	var ae *APIError
	if errors.As(err, &ae) {
		return ae, true
	}
	return nil, false
}

// IsCode сообщает, что ошибка — ошибка API с данным кодом.
func IsCode(err error, code string) bool {
	ae, ok := AsAPIError(err)
	return ok && ae.Code == code
}

func parseProblem(status int, body []byte) error {
	var p struct {
		Code      string         `json:"code"`
		Title     string         `json:"title"`
		Detail    string         `json:"detail"`
		RequestID *string        `json:"request_id"`
		Extra     map[string]any `json:"extra"`
	}
	ae := &APIError{Status: status, Code: "unknown", Detail: strings.TrimSpace(string(body))}
	if len(ae.Detail) > 200 {
		ae.Detail = ae.Detail[:200]
	}
	if json.Unmarshal(body, &p) == nil && p.Code != "" {
		ae.Code, ae.Title, ae.Detail, ae.Extra = p.Code, p.Title, p.Detail, p.Extra
		if p.RequestID != nil {
			ae.RequestID = *p.RequestID
		}
	}
	return ae
}

func decode[T any](body []byte, status int) (*T, error) {
	if status < 200 || status > 299 {
		return nil, parseProblem(status, body)
	}
	var v T
	if err := json.Unmarshal(body, &v); err != nil {
		return nil, fmt.Errorf("decode response: %w", err)
	}
	return &v, nil
}

// noContent — итог запроса, у которого в ответе нет тела.
func noContent(body []byte, status int) error {
	if status < 200 || status > 299 {
		return parseProblem(status, body)
	}
	return nil
}

// Hub — типизированная обёртка над сгенерированным клиентом для ботов: успешные ответы разбираются в модели,
// ошибки — в *APIError. Пользователь и идентификатор запроса берутся из контекста (WithUser, WithRequestID).
type Hub struct {
	c *ClientWithResponses
}

// NewHub создаёт клиент хаба.
func NewHub(baseURL, serviceToken string) (*Hub, error) {
	c, err := New(baseURL, serviceToken)
	if err != nil {
		return nil, err
	}
	return &Hub{c: c}, nil
}

// NewHubFrom оборачивает готовый клиент (тесты).
func NewHubFrom(c *ClientWithResponses) *Hub { return &Hub{c: c} }

func (h *Hub) Ping(ctx context.Context) (*Pong, error) {
	r, err := h.c.PingWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[Pong](r.Body, r.StatusCode())
}

func (h *Hub) Me(ctx context.Context) (*Profile, error) {
	r, err := h.c.GetMeWithResponse(ctx, nil)
	if err != nil {
		return nil, err
	}
	return decode[Profile](r.Body, r.StatusCode())
}

func (h *Hub) PatchMe(ctx context.Context, p PatchProfile) (*Profile, error) {
	r, err := h.c.PatchMeWithResponse(ctx, p)
	if err != nil {
		return nil, err
	}
	return decode[Profile](r.Body, r.StatusCode())
}

func (h *Hub) PutSettings(ctx context.Context, s PutSettings) (*Settings, error) {
	r, err := h.c.PutSettingsWithResponse(ctx, s)
	if err != nil {
		return nil, err
	}
	return decode[Settings](r.Body, r.StatusCode())
}

func (h *Hub) BotState(ctx context.Context, req BotStateRequest) (*BotState, error) {
	r, err := h.c.BotStateWithResponse(ctx, req)
	if err != nil {
		return nil, err
	}
	return decode[BotState](r.Body, r.StatusCode())
}

func (h *Hub) Entitlements(ctx context.Context) (*Entitlements, error) {
	r, err := h.c.GetEntitlementsWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[Entitlements](r.Body, r.StatusCode())
}

func (h *Hub) Feature(ctx context.Context, key string) (*FeatureState, error) {
	r, err := h.c.GetFeatureWithResponse(ctx, key)
	if err != nil {
		return nil, err
	}
	return decode[FeatureState](r.Body, r.StatusCode())
}

// Consume потребляет лимит атомарно. Исчерпан: IsCode(err, "limit_exceeded"); выключен на тарифе: "feature_disabled".
func (h *Hub) Consume(ctx context.Context, key string, amount int64) (*UsageResult, error) {
	r, err := h.c.PostUsageWithResponse(ctx, key, UsageRequest{Amount: &amount})
	if err != nil {
		return nil, err
	}
	return decode[UsageResult](r.Body, r.StatusCode())
}

func (h *Hub) Referrals(ctx context.Context) (*ReferralInfo, error) {
	r, err := h.c.GetReferralsWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[ReferralInfo](r.Body, r.StatusCode())
}

func (h *Hub) Bots(ctx context.Context) ([]BotInfo, error) {
	r, err := h.c.ListBotsWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	v, err := decode[[]BotInfo](r.Body, r.StatusCode())
	if err != nil {
		return nil, err
	}
	return *v, nil
}

// RegisterSelf сообщает API Telegram username этого бота и включён ли у него главный миниапп (результат getMe).
func (h *Hub) RegisterSelf(ctx context.Context, username string, miniApp bool) (*BotInfo, error) {
	r, err := h.c.RegisterSelfWithResponse(ctx, RegisterSelf{Username: username, MiniApp: &miniApp})
	if err != nil {
		return nil, err
	}
	return decode[BotInfo](r.Body, r.StatusCode())
}

func (h *Hub) Plans(ctx context.Context) ([]PlanInfo, error) {
	r, err := h.c.ListPlansWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	v, err := decode[[]PlanInfo](r.Body, r.StatusCode())
	if err != nil {
		return nil, err
	}
	return *v, nil
}

// ---------- платежи (токен со scope payments, только бот-хаб) ----------

func (h *Hub) CreateInvoice(ctx context.Context, planCode string) (*Invoice, error) {
	r, err := h.c.CreateInvoiceWithResponse(ctx, InvoiceRequest{PlanCode: planCode})
	if err != nil {
		return nil, err
	}
	return decode[Invoice](r.Body, r.StatusCode())
}

func (h *Hub) PreCheckout(ctx context.Context, req PreCheckoutRequest) (*PreCheckoutDecision, error) {
	r, err := h.c.PreCheckoutWithResponse(ctx, req)
	if err != nil {
		return nil, err
	}
	return decode[PreCheckoutDecision](r.Body, r.StatusCode())
}

// RecordPayment записывает успешный платёж. Идемпотентно: повтор возвращает прежний результат (Duplicate = true).
// Платёж с неверной подписью API сохраняет без выдачи доступа и отвечает ошибкой payment_invalid.
func (h *Hub) RecordPayment(ctx context.Context, req SuccessfulPaymentRequest) (*RecordedPayment, error) {
	r, err := h.c.SuccessfulWithResponse(ctx, req)
	if err != nil {
		return nil, err
	}
	return decode[RecordedPayment](r.Body, r.StatusCode())
}

func (h *Hub) Refund(ctx context.Context, chargeID, reason string) (*RefundResult, error) {
	req := RefundRequest{TelegramPaymentChargeId: chargeID}
	if reason != "" {
		req.Reason = &reason
	}
	r, err := h.c.RefundWithResponse(ctx, req)
	if err != nil {
		return nil, err
	}
	return decode[RefundResult](r.Body, r.StatusCode())
}

func (h *Hub) PaymentByCharge(ctx context.Context, chargeID string) (*PaymentLookup, error) {
	r, err := h.c.ByChargeWithResponse(ctx, chargeID)
	if err != nil {
		return nil, err
	}
	return decode[PaymentLookup](r.Body, r.StatusCode())
}

func (h *Hub) PaymentSubscription(ctx context.Context) (*PaymentSubscription, error) {
	r, err := h.c.SubscriptionWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[PaymentSubscription](r.Body, r.StatusCode())
}

// SetAutoRenew фиксирует отмену (false) или возобновление (true) автопродления. reason: user, telegram, renewal_failed.
func (h *Hub) SetAutoRenew(ctx context.Context, autoRenew bool, reason string) (*SubscriptionInfo, error) {
	req := AutoRenewRequest{AutoRenew: autoRenew}
	if reason != "" {
		req.Reason = &reason
	}
	r, err := h.c.AutoRenewWithResponse(ctx, req)
	if err != nil {
		return nil, err
	}
	return decode[SubscriptionInfo](r.Body, r.StatusCode())
}

// DigestExchange получает задание или подтверждает результат операции announcer.
func (h *Hub) DigestExchange(ctx context.Context, body DigestRequest) (*DigestReply, error) {
	r, err := h.c.DigestExchangeWithResponse(ctx, body)
	if err != nil {
		return nil, err
	}
	return decode[DigestReply](r.Body, r.StatusCode())
}

// EditorialExchange получает версию выпуска или передаёт действие модератора.
func (h *Hub) EditorialExchange(ctx context.Context, body EditorialRequest) (*EditorialReply, error) {
	r, err := h.c.EditorialExchangeWithResponse(ctx, body)
	if err != nil {
		return nil, err
	}
	return decode[EditorialReply](r.Body, r.StatusCode())
}

// EditorialTopic передаёт решение модератора по теме.
func (h *Hub) EditorialTopic(ctx context.Context, body EditorialTopicRequest) (*EditorialAccepted, error) {
	r, err := h.c.EditorialTopicWithResponse(ctx, body)
	if err != nil {
		return nil, err
	}
	return decode[EditorialAccepted](r.Body, r.StatusCode())
}

// ChannelSync сообщает, что изменилось в канале, и берёт порцию проверок и удалений.
func (h *Hub) ChannelSync(ctx context.Context, body ChannelSync) (*ChannelWork, error) {
	r, err := h.c.ChannelSyncWithResponse(ctx, body)
	if err != nil {
		return nil, err
	}
	return decode[ChannelWork](r.Body, r.StatusCode())
}

// EditorialVotes передаёт голоса закрытого опроса.
func (h *Hub) EditorialVotes(ctx context.Context, body EditorialVotes) (*EditorialAccepted, error) {
	r, err := h.c.EditorialVotesWithResponse(ctx, body)
	if err != nil {
		return nil, err
	}
	return decode[EditorialAccepted](r.Body, r.StatusCode())
}
