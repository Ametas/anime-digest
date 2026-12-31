package main

import (
	"context"
	"errors"
	"strings"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botrun"
	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"
)

// Канал ведёт сервис публикаций (`crates/publisher/src/services/channel_posts.rs`), бот только сообщает, что в нём происходит. О новых постах людей и правках Telegram
// присылает события, об удалении — нет, поэтому последние посты проверяем сами.
const channelSyncEvery = 2 * time.Minute

func (d digestTransport) attachChannel(app *botrun.App) {
	var own []digestTransport
	for _, c := range d.each() {
		if c.channel < 0 {
			own = append(own, c)
		}
	}
	if len(own) == 0 {
		return
	}
	attached := app.Attached
	app.Attached = func(tg *bot.Bot) {
		attached(tg)
		tg.RegisterHandlerMatchFunc(func(u *models.Update) bool { return u.ChannelPost != nil || u.EditedChannelPost != nil }, d.channelPost)
	}
	for _, c := range own {
		c.watchChannel(app)
	}
}

func (d digestTransport) watchChannel(app *botrun.App) {
	app.Background = append(app.Background, func(ctx context.Context, tg *bot.Bot) {
		d.reportChannel(ctx, tg)
		tick := time.NewTicker(channelSyncEvery)
		defer tick.Stop()
		for {
			if err := d.syncChannel(ctx, tg); err != nil && ctx.Err() == nil {
				d.log.Error("channel sync", "err", err)
			}
			select {
			case <-ctx.Done():
				return
			case <-tick.C:
			}
		}
	})
}

// Имя канала нужно сайту для ссылок на посты.
func (d digestTransport) reportChannel(ctx context.Context, tg *bot.Bot) {
	chat, err := tg.GetChat(ctx, &bot.GetChatParams{ChatID: d.channel})
	if err == nil {
		_, err = d.api.ChannelSync(ctx, apiclient.ChannelSync{Channel: d.channel, Username: &chat.Username})
	}
	if err != nil {
		d.log.Error("channel info", "err", err)
	}
}

// Пост или правка человека. Свои посты бот в событиях не получает: их API знает от публикации.
func (d digestTransport) channelPost(ctx context.Context, tg *bot.Bot, u *models.Update) {
	m := u.ChannelPost
	if m == nil {
		m = u.EditedChannelPost
	}
	if m == nil {
		return
	}
	for _, c := range d.each() {
		if c.channel == m.Chat.ID {
			c.ownChannelPost(ctx, tg, m)
		}
	}
}

func (d digestTransport) ownChannelPost(ctx context.Context, tg *bot.Bot, m *models.Message) {
	// «Канал закрепил сообщение»: сам закреп остаётся, а строка в ленте только шумит.
	if m.PinnedMessage != nil {
		if _, err := tg.DeleteMessage(ctx, &bot.DeleteMessageParams{ChatID: d.channel, MessageID: m.ID}); err != nil {
			d.log.Error("channel pin notice", "message_id", m.ID, "err", err)
		}
		return
	}
	text := m.Text
	if text == "" {
		text = m.Caption
	}
	seen := []apiclient.ChannelSeen{{MessageId: int32(m.ID), Text: text, PostedAt: time.Unix(int64(m.Date), 0).UTC(), Buttons: m.ReplyMarkup != nil}}
	if _, err := d.api.ChannelSync(ctx, apiclient.ChannelSync{Channel: d.channel, Seen: &seen}); err != nil {
		d.log.Error("channel post", "message_id", m.ID, "err", err)
	}
}

// Один обход: удалить то, что попросили в админке, и проверить порцию последних постов.
func (d digestTransport) syncChannel(ctx context.Context, tg *bot.Bot) error {
	claim := true
	work, err := d.api.ChannelSync(ctx, apiclient.ChannelSync{Channel: d.channel, Claim: &claim})
	if err != nil {
		return err
	}
	var gone, refused []int32
	var failed error
	for _, r := range work.Remove {
		done, err := d.removePost(ctx, tg, r)
		switch {
		case err != nil:
			failed = err
		case done:
			gone = append(gone, r.MessageId)
		default:
			refused = append(refused, r.MessageId)
		}
	}
	for _, id := range work.Check {
		// лимит или обрыв связи: остальное проверим в следующий раз
		if failed != nil {
			break
		}
		missing, err := d.postMissing(ctx, tg, int(id))
		if failed = err; missing {
			gone = append(gone, id)
		}
	}
	if len(gone)+len(refused) > 0 {
		if _, err := d.api.ChannelSync(ctx, apiclient.ChannelSync{Channel: d.channel, Gone: &gone, Refused: &refused}); err != nil {
			return err
		}
		d.log.Info("channel posts", "gone", gone, "refused", refused)
	}
	return failed
}

// Пропал ли пост. Просим поставить ту же пустую клавиатуру: у живого поста Telegram отвечает «не изменён», и читатели ничего не замечают.
func (d digestTransport) postMissing(ctx context.Context, tg *bot.Bot, id int) (bool, error) {
	_, err := tg.EditMessageReplyMarkup(ctx, &bot.EditMessageReplyMarkupParams{ChatID: d.channel, MessageID: id})
	if err == nil {
		return false, nil
	}
	if !errors.Is(err, bot.ErrorBadRequest) {
		return false, err
	}
	text := strings.ToLower(err.Error())
	switch {
	case strings.Contains(text, "message to edit not found"), strings.Contains(text, "message_id_invalid"):
		return true, nil
	case !strings.Contains(text, "not modified"):
		// ответ незнакомый: считаем пост живым, причина останется в журнале
		d.log.Warn("channel post check", "message_id", id, "err", err)
	}
	return false, nil
}

// true — поста в канале больше нет, false — Telegram не разрешил удалить. Ошибка — исход неизвестен, повторим.
func (d digestTransport) removePost(ctx context.Context, tg *bot.Bot, r apiclient.ChannelRemoval) (bool, error) {
	_, err := tg.DeleteMessage(ctx, &bot.DeleteMessageParams{ChatID: d.channel, MessageID: int(r.MessageId)})
	if err != nil && !strings.Contains(strings.ToLower(err.Error()), "message to delete not found") {
		if errors.Is(err, bot.ErrorBadRequest) || errors.Is(err, bot.ErrorForbidden) {
			d.log.Error("channel post removal", "message_id", r.MessageId, "err", err)
			return false, nil
		}
		return false, err
	}
	if r.PollId != nil && *r.PollId > 0 {
		if _, err := tg.DeleteMessage(ctx, &bot.DeleteMessageParams{ChatID: d.channel, MessageID: int(*r.PollId)}); err != nil {
			d.log.Error("channel poll removal", "message_id", *r.PollId, "err", err)
		}
	}
	return true, nil
}
