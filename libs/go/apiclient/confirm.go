package apiclient

import "context"

// Подтверждение опасных действий сайта в боте хаба (S2, docs/web-design.md §6.5а). Чужой, истёкший и использованный запрос:
// IsCode(err, "not_found"). Решать может только бот хаба (у другого бота — forbidden).

// Confirmation — запрос подтверждения пользователя: действие, IP, устройство и принятое решение.
func (h *Hub) Confirmation(ctx context.Context, id string) (*Confirmation, error) {
	r, err := h.c.GetConfirmationWithResponse(ctx, id)
	if err != nil {
		return nil, err
	}
	return decode[Confirmation](r.Body, r.StatusCode())
}

// DecideConfirmation — «Подтвердить» (approve) или «Отклонить». Решённый запрос не меняется: ответ — принятое ранее решение.
func (h *Hub) DecideConfirmation(ctx context.Context, id string, approve bool) (*Confirmation, error) {
	r, err := h.c.DecideConfirmationWithResponse(ctx, id, DecideConfirmation{Approve: approve})
	if err != nil {
		return nil, err
	}
	return decode[Confirmation](r.Body, r.StatusCode())
}
