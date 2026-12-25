package apiclient

import "context"

// Обращения в поддержку (токен со scope support, только бот-хаб). Текст сообщений в API не передаётся.

// SupportOpen возвращает открытое обращение пользователя из контекста (или заводит новое). Слишком много сообщений за час: "rate_limited".
func (h *Hub) SupportOpen(ctx context.Context, topic SupportTopic) (*SupportTicket, error) {
	r, err := h.c.OpenSupportTicketWithResponse(ctx, OpenSupportTicket{Topic: &topic})
	if err != nil {
		return nil, err
	}
	return decode[SupportTicket](r.Body, r.StatusCode())
}

// SupportAddPost запоминает пост канала поддержки: копию сообщения человека или (userMessageID = 0) шапку обращения.
func (h *Hub) SupportAddPost(ctx context.Context, ticketID, messageID, userMessageID int64) error {
	post := SupportPost{MessageId: messageID}
	if userMessageID != 0 {
		post.UserMessageId = &userMessageID
	}
	r, err := h.c.AddSupportPostWithResponse(ctx, ticketID, post)
	if err != nil {
		return err
	}
	return noContent(r.Body, r.StatusCode())
}

// SupportRecipient находит, кому передать ответ на пост канала поддержки; пост не из обращений: "not_found".
func (h *Hub) SupportRecipient(ctx context.Context, messageID int64) (*SupportRecipient, error) {
	r, err := h.c.SupportRecipientWithResponse(ctx, SupportReplyTo{MessageId: messageID})
	if err != nil {
		return nil, err
	}
	return decode[SupportRecipient](r.Body, r.StatusCode())
}

func (h *Hub) SupportClose(ctx context.Context, ticketID int64) error {
	r, err := h.c.CloseSupportTicketWithResponse(ctx, ticketID)
	if err != nil {
		return err
	}
	return noContent(r.Body, r.StatusCode())
}
