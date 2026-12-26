package apiclient

import "context"

// Поддержка (токен со scope support, только бот-хаб). Текст сообщений в API не передаётся.

// SupportMessage сообщает, что пользователь из контекста пишет в поддержку. Слишком много сообщений за час: "rate_limited".
func (h *Hub) SupportMessage(ctx context.Context) (*SupportThread, error) {
	r, err := h.c.SupportMessageWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[SupportThread](r.Body, r.StatusCode())
}

// SupportPutTopic запоминает топик, созданный для пользователя из контекста.
func (h *Hub) SupportPutTopic(ctx context.Context, topicID int64) error {
	r, err := h.c.PutSupportTopicWithResponse(ctx, PutSupportTopic{TopicId: topicID})
	if err != nil {
		return err
	}
	return noContent(r.Body, r.StatusCode())
}

// SupportAddPost запоминает копию сообщения пользователя в его топике.
func (h *Hub) SupportAddPost(ctx context.Context, messageID, userMessageID int64) error {
	r, err := h.c.AddSupportPostWithResponse(ctx, SupportPost{MessageId: messageID, UserMessageId: userMessageID})
	if err != nil {
		return err
	}
	return noContent(r.Body, r.StatusCode())
}

// SupportRecipient находит, кому передать сообщение команды: по топику, а если его нет (0) — по сообщению, на которое ответили.
// Никто здесь с поддержкой не говорит: "not_found".
func (h *Hub) SupportRecipient(ctx context.Context, topicID, replyTo int64) (*SupportRecipient, error) {
	r, err := h.c.SupportRecipientWithResponse(ctx, SupportAnswer{TopicId: optional(topicID), ReplyTo: optional(replyTo)})
	if err != nil {
		return nil, err
	}
	return decode[SupportRecipient](r.Body, r.StatusCode())
}

func (h *Hub) SupportPutStatus(ctx context.Context, topicID int64, status SupportStatus) error {
	r, err := h.c.PutSupportStatusWithResponse(ctx, topicID, PutSupportStatus{Status: status})
	if err != nil {
		return err
	}
	return noContent(r.Body, r.StatusCode())
}

// optional — необязательный id в запросе: 0 значит «не указан».
func optional(id int64) *int64 {
	if id == 0 {
		return nil
	}
	return &id
}
