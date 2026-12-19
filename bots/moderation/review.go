package main

import (
	"context"
	"errors"
	"fmt"
	"strconv"
	"strings"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/events"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

// Проверка сайтов из ссылок «где смотрел» (дневник). API при первой ссылке на новый сайт пишет событие `moderation.site_review`;
// бот присылает его админам в свой топик чата модерации с двумя кнопками. Кнопки принимает только админ чата, после вердикта
// сообщение переписывается на итог, кнопки исчезают.

const (
	topicSiteReview = "moderation.site_review"
	// cbVerdict — префикс callback_data: `sv:<id проверки>:a|r` (approve / reject).
	cbVerdict = "sv"
)

// siteReview — данные события: что показать модераторам. Без сведений о пользователе.
type siteReview struct {
	SiteID    int64  `json:"site_id"`
	Host      string `json:"host"`
	SampleURL string `json:"sample_url"`
}

// kvStore — маленькое хранилище для id топика (Redis; в тестах память).
type kvStore interface {
	Get(ctx context.Context, key string) (string, bool, error)
	Set(ctx context.Context, key, value string) error
	Del(ctx context.Context, key string) error
}

func (b *Bot) topicKey() string { return "moderation:topic:" + strconv.FormatInt(b.chatID, 10) }

// topicID возвращает id топика модерации; если его ещё нет — создаёт и запоминает. Нужны права админа `can_manage_topics`
// в чате с включёнными топиками (форум).
func (b *Bot) topicID(ctx context.Context) (int, error) {
	if v, ok, err := b.kv.Get(ctx, b.topicKey()); err != nil {
		return 0, err
	} else if ok {
		if id, convErr := strconv.Atoi(v); convErr == nil && id > 0 {
			return id, nil
		}
	}
	topic, err := b.tg.CreateForumTopic(ctx, &bot.CreateForumTopicParams{ChatID: b.chatID, Name: b.topicName})
	if err != nil {
		return 0, fmt.Errorf("create forum topic (чат должен быть форумом, бот — админом с правом управлять топиками): %w", err)
	}
	if err := b.kv.Set(ctx, b.topicKey(), strconv.Itoa(topic.MessageThreadID)); err != nil {
		return 0, err
	}
	b.log.Info("moderation topic created", "chat", b.chatID, "thread", topic.MessageThreadID)
	return topic.MessageThreadID, nil
}

// errHas — ошибка Telegram содержит одну из подстрок (без учёта регистра): описания ошибок не стандартизованы.
func errHas(err error, parts ...string) bool {
	s := strings.ToLower(err.Error())
	for _, p := range parts {
		if strings.Contains(s, p) {
			return true
		}
	}
	return false
}

// handleDomainEvent — доменный стрим `events.moderation`. Не настроенный чат или сбой Telegram — ошибка: событие остаётся в pending
// и будет прочитано после перезапуска бота. Повторная доставка того же события даёт второе сообщение; это безопасно: вердикт
// по сайту один, на второе нажатие бот ответит итогом.
func (b *Bot) handleDomainEvent(ctx context.Context, ev redisconsumer.Event) error {
	env, err := events.FromFields(ev.Fields)
	if err != nil {
		return nil
	}
	switch env.Topic {
	case topicSiteReview:
	case topicCSPViolation:
		return b.handleCSPViolation(ctx, ev, env)
	default:
		return nil
	}
	var d siteReview
	if err := env.Decode(&d); err != nil || d.SiteID == 0 || d.Host == "" {
		b.log.Warn("malformed site review event, dropped", "id", ev.ID)
		return nil
	}
	if b.chatID == 0 {
		return errors.New("MODERATION_CHAT_ID не задан: проверка сайта ждёт настройки чата")
	}
	return b.sendToTopic(ctx, reviewText(d), reviewKeyboard(d.SiteID))
}

// sendToTopic присылает сообщение в топик модерации. Топик удалили — создаём новый; закрыли — открываем. markup — кнопки или nil.
func (b *Bot) sendToTopic(ctx context.Context, text string, markup models.ReplyMarkup) error {
	var lastErr error
	for range 2 {
		thread, err := b.topicID(ctx)
		if err != nil {
			return err
		}
		_, err = b.tg.SendMessage(ctx, &bot.SendMessageParams{
			ChatID:             b.chatID,
			MessageThreadID:    thread,
			Text:               text,
			ReplyMarkup:        markup,
			LinkPreviewOptions: noPreview(),
		})
		if err == nil {
			return nil
		}
		lastErr = err
		switch {
		case errHas(err, "thread not found", "topic_deleted", "topic deleted"):
			if delErr := b.kv.Del(ctx, b.topicKey()); delErr != nil {
				return delErr
			}
		case errHas(err, "topic_closed", "topic closed"):
			if _, reopenErr := b.tg.ReopenForumTopic(ctx, &bot.ReopenForumTopicParams{ChatID: b.chatID, MessageThreadID: thread}); reopenErr != nil {
				return reopenErr
			}
		default:
			return err
		}
	}
	return lastErr
}

func noPreview() *models.LinkPreviewOptions {
	off := true
	return &models.LinkPreviewOptions{IsDisabled: &off}
}

func reviewText(d siteReview) string {
	return fmt.Sprintf("Новый сайт в ссылках «где смотрел» ждёт проверки.\n\nСайт: %s\nПример ссылки: %s\n\nНужна ли такая ссылка пользователям? Решает любой админ чата.", d.Host, d.SampleURL)
}

func reviewKeyboard(siteID int64) *models.InlineKeyboardMarkup {
	id := strconv.FormatInt(siteID, 10)
	return &models.InlineKeyboardMarkup{InlineKeyboard: [][]models.InlineKeyboardButton{{
		{Text: "✅ Одобрить", CallbackData: cbVerdict + ":" + id + ":a", Style: "success"},
		{Text: "🚫 Отклонить", CallbackData: cbVerdict + ":" + id + ":r", Style: "danger"},
	}}}
}

// parseVerdictData разбирает `sv:<id>:a|r`.
func parseVerdictData(data string) (siteID int64, approve bool, ok bool) {
	parts := strings.Split(data, ":")
	if len(parts) != 3 || parts[0] != cbVerdict || (parts[2] != "a" && parts[2] != "r") {
		return 0, false, false
	}
	id, err := strconv.ParseInt(parts[1], 10, 64)
	if err != nil || id <= 0 {
		return 0, false, false
	}
	return id, parts[2] == "a", true
}

func (b *Bot) answer(ctx context.Context, tg *bot.Bot, id, text string, alert bool) {
	if _, err := tg.AnswerCallbackQuery(ctx, &bot.AnswerCallbackQueryParams{CallbackQueryID: id, Text: text, ShowAlert: alert}); err != nil {
		b.log.Warn("answer callback", "err", err)
	}
}

// isChatAdmin — создатель или администратор чата.
func isChatAdmin(m *models.ChatMember) bool {
	return m != nil && (m.Type == models.ChatMemberTypeOwner || m.Type == models.ChatMemberTypeAdministrator)
}

// handleVerdict — нажатие кнопки проверки. Реагирует только на админов чата модерации; чужие чаты и неадмины ничего не меняют.
func (b *Bot) handleVerdict(ctx context.Context, tg *bot.Bot, update *models.Update) {
	cq := update.CallbackQuery
	if cq == nil {
		return
	}
	msg := cq.Message.Message
	siteID, approve, ok := parseVerdictData(cq.Data)
	if !ok || msg == nil || b.chatID == 0 || msg.Chat.ID != b.chatID {
		b.answer(ctx, tg, cq.ID, "", false)
		return
	}
	member, err := tg.GetChatMember(ctx, &bot.GetChatMemberParams{ChatID: b.chatID, UserID: cq.From.ID})
	if err != nil {
		b.log.Error("get chat member", "err", err)
		b.answer(ctx, tg, cq.ID, "Не удалось проверить права, попробуйте ещё раз", true)
		return
	}
	if !isChatAdmin(member) {
		b.answer(ctx, tg, cq.ID, "Решать могут только админы чата", true)
		return
	}
	res, err := b.api.SiteVerdict(ctx, siteID, cq.From.ID, approve)
	if err != nil {
		b.log.Error("site verdict", "site", siteID, "err", err)
		b.answer(ctx, tg, cq.ID, "Не удалось сохранить вердикт, нажмите ещё раз", true)
		return
	}
	_, err = tg.EditMessageText(ctx, &bot.EditMessageTextParams{
		ChatID:             b.chatID,
		MessageID:          msg.ID,
		Text:               verdictText(res.Host, res.SampleUrl, res.Status, res.Changed, moderatorName(&cq.From), b.now()),
		ReplyMarkup:        &models.InlineKeyboardMarkup{InlineKeyboard: [][]models.InlineKeyboardButton{}},
		LinkPreviewOptions: noPreview(),
	})
	if err != nil {
		b.log.Error("edit review message", "err", err)
	}
	b.answer(ctx, tg, cq.ID, "", false)
}

func moderatorName(u *models.User) string {
	name := strings.TrimSpace(u.FirstName + " " + u.LastName)
	if u.Username != "" {
		name += " (@" + u.Username + ")"
	}
	if name == "" {
		name = "админ"
	}
	return name
}

// verdictText — итоговый текст сообщения. changed == false: по сайту уже решили раньше, показываем действующее решение.
func verdictText(host, sample, status string, changed bool, who string, at time.Time) string {
	site := fmt.Sprintf("Сайт: %s\nПример ссылки: %s", host, sample)
	word := "одобрен"
	icon := "✅"
	if status == "rejected" {
		word, icon = "отклонён", "🚫"
	}
	if !changed {
		return fmt.Sprintf("ℹ️ По этому сайту уже решено: %s.\n\n%s", word, site)
	}
	return fmt.Sprintf("%s Сайт %s.\n\n%s\n\nРешил: %s, %s", icon, word, site, who, at.UTC().Format("02.01.2006 15:04 UTC"))
}

// startup создаёт топик заранее (если чат настроен), чтобы админы видели его сразу, а не после первой проверки.
// Сбой не фатален: топик будет создан при первой проверке; причина — в логе.
func (b *Bot) startup(ctx context.Context, _ *bot.Bot) {
	if b.chatID == 0 {
		b.log.Warn("MODERATION_CHAT_ID не задан: проверки сайтов будут ждать в стриме, пока чат не настроят и бот не перезапустят")
		return
	}
	if _, err := b.topicID(ctx); err != nil {
		b.log.Error("moderation topic is not ready", "err", err)
	}
}
