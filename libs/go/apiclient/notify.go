package apiclient

import "context"

// Уведомления о выходе серий. Все правила (доступность, тариф, разбор времени, реакция) — в API; бот только спрашивает.

// NotifyTitle — состояние уведомлений по тайтлу для подменю тайтла.
func (h *Hub) NotifyTitle(ctx context.Context, titleID int64) (*TitleNotify, error) {
	r, err := h.c.GetTitleNotifyWithResponse(ctx, titleID)
	if err != nil {
		return nil, err
	}
	return decode[TitleNotify](r.Body, r.StatusCode())
}

// NotifySubscribe подписывает на выход серий (идемпотентно). withDub == nil — абзац об озвучке не менять.
// Завершённый тайтл: IsCode(err, "conflict"); лимит тарифа: IsCode(err, "limit_exceeded").
func (h *Hub) NotifySubscribe(ctx context.Context, titleID int64, withDub *bool) (*TitleNotify, error) {
	r, err := h.c.SubscribeTitleNotifyWithResponse(ctx, titleID, PutSubscription{WithDub: withDub})
	if err != nil {
		return nil, err
	}
	return decode[TitleNotify](r.Body, r.StatusCode())
}

// NotifyUnsubscribe отписывает от выхода серий (идемпотентно).
func (h *Hub) NotifyUnsubscribe(ctx context.Context, titleID int64) error {
	r, err := h.c.UnsubscribeTitleNotifyWithResponse(ctx, titleID)
	if err != nil {
		return err
	}
	if s := r.StatusCode(); s < 200 || s > 299 {
		return parseProblem(s, r.Body)
	}
	return nil
}

// NotifySettings — время уведомления пользователя с учётом тарифа.
func (h *Hub) NotifySettings(ctx context.Context) (*NotifySettings, error) {
	r, err := h.c.GetNotifySettingsWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[NotifySettings](r.Body, r.StatusCode())
}

// NotifySetLead меняет время уведомления: текст пользователя уходит в API как есть («1ч25м», «час 25»), разбор — там.
// Непонятный текст: IsCode(err, "invalid_payload") (в сообщении подсказка формата); не Pro: IsCode(err, "feature_disabled").
func (h *Hub) NotifySetLead(ctx context.Context, text string) (*NotifySettings, error) {
	r, err := h.c.PutNotifySettingsWithResponse(ctx, PutNotifySettings{Lead: &text})
	if err != nil {
		return nil, err
	}
	return decode[NotifySettings](r.Body, r.StatusCode())
}

// NotifyAck — реакция на уведомление: открыл дневник (AckActionOpen) или отписался (AckActionUnsubscribe).
func (h *Hub) NotifyAck(ctx context.Context, deliveryID int64, action AckAction) (*AckResult, error) {
	r, err := h.c.AckNotifyDeliveryWithResponse(ctx, deliveryID, AckRequest{Action: action})
	if err != nil {
		return nil, err
	}
	return decode[AckResult](r.Body, r.StatusCode())
}

// NotifySubscriptions — все подписки на выход серий (активные и завершающиеся) с остатком лимита тарифа.
func (h *Hub) NotifySubscriptions(ctx context.Context) (*Subscriptions, error) {
	r, err := h.c.ListNotifySubscriptionsWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[Subscriptions](r.Body, r.StatusCode())
}
