package main

import (
	"context"
	"encoding/json"
	"errors"
	"strings"

	"github.com/go-telegram/bot"
)

// Закреп в теме модерации: одобренное превью закреплено, пока не вышло и не заменено. Что и когда закреплять, решает API
// (`crates/publisher/src/services/editorial/recovery.rs`). Закреп — удобство, поэтому сбой не останавливает очередь событий и не повторяется.
func (d digestTransport) pinPreview(ctx context.Context, tg *bot.Bot, data string) {
	var p struct {
		MessageID int  `json:"message_id"`
		Pinned    bool `json:"pinned"`
	}
	if err := json.Unmarshal([]byte(data), &p); err != nil || p.MessageID <= 0 {
		d.log.Error("editorial pin", "data", data, "err", err)
		return
	}
	var err error
	if p.Pinned {
		_, err = tg.PinChatMessage(ctx, &bot.PinChatMessageParams{ChatID: d.chat, MessageID: p.MessageID, DisableNotification: true})
	} else {
		_, err = tg.UnpinChatMessage(ctx, &bot.UnpinChatMessageParams{ChatID: d.chat, MessageID: p.MessageID})
		// превью и не было закреплено или его уже удалили
		if errors.Is(err, bot.ErrorBadRequest) && strings.Contains(strings.ToLower(err.Error()), "not found") {
			return
		}
	}
	if err != nil {
		d.log.Error("editorial pin", "message_id", p.MessageID, "pinned", p.Pinned, "err", err)
	}
}
