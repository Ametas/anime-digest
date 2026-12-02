package main

// Самолечение имён друзей. Имя друг получает от самого себя: бот присылает его в API при каждом обращении друга (`botmw`), но пока друг
// не писал боту после появления этого поля, у него «Без имени». Когда экран друзей находит таких, бот спрашивает имена у Telegram
// (`getChat` работает для всех, кто запускал бота) и записывает их в API; API принимает имена только для друзей и только вместо пустых.
// Идентификаторы Telegram нужны лишь для этого вызова и на экраны не попадают.

import (
	"context"
	"strings"
	"sync"
	"time"

	"github.com/go-telegram/bot"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

const (
	// nameRetry — как долго не спрашивать Telegram о том, кого уже спрашивали: друг мог заблокировать бота или скрыть имя.
	nameRetry = 6 * time.Hour
	// namesPerView — сколько друзей спрашиваем за один показ экрана: каждый вопрос — вызов Telegram.
	namesPerView = 5
	// nameTimeout — потолок на один вызов getChat: экран не ждёт Telegram дольше.
	nameTimeout = 2 * time.Second
)

// nameTries помнит, кого недавно спрашивали (в памяти бота: после перезапуска спросим ещё раз, этого достаточно).
type nameTries struct {
	mu   sync.Mutex
	last map[int64]time.Time
}

// take отмечает попытку и сообщает, можно ли спрашивать этого человека сейчас.
func (n *nameTries) take(id int64, now time.Time) bool {
	n.mu.Lock()
	defer n.mu.Unlock()
	if n.last == nil {
		n.last = map[int64]time.Time{}
	}
	if t, ok := n.last[id]; ok && now.Sub(t) < nameRetry {
		return false
	}
	n.last[id] = now
	return true
}

// telegramName — имя и фамилия из ответа Telegram.
func telegramName(first, last string) string {
	return strings.TrimSpace(strings.TrimSpace(first) + " " + strings.TrimSpace(last))
}

// healFriendNames спрашивает у Telegram имена друзей, у которых их нет, и записывает в API. true — что-то записано и список стоит перечитать.
func (b *Bot) healFriendNames(ctx context.Context) bool {
	ids, err := b.api.FriendsUnnamed(ctx)
	if err != nil || len(ids) == 0 {
		return false
	}
	var found []apiclient.TelegramName
	now := time.Now()
	for _, id := range ids {
		if len(found) >= namesPerView {
			break
		}
		if !b.nameTries.take(id, now) {
			continue
		}
		cctx, cancel := context.WithTimeout(ctx, nameTimeout)
		chat, err := b.tg.GetChat(cctx, &bot.GetChatParams{ChatID: id})
		cancel()
		if err != nil || chat == nil {
			b.log.Debug("friend name not taken from Telegram", "err", err)
			continue
		}
		if name := telegramName(chat.FirstName, chat.LastName); name != "" {
			found = append(found, apiclient.TelegramName{TelegramId: id, Name: name})
		}
	}
	if len(found) == 0 {
		return false
	}
	saved, err := b.api.FriendsNamesPut(ctx, found)
	if err != nil {
		b.log.Warn("friend names not saved", "err", err)
		return false
	}
	return saved > 0
}
