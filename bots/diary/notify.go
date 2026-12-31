package main

// Уведомления о выходе серий. Бот ничего не решает: доступность, тариф, разбор времени, реакция на уведомление — в API
// (`/v1/me/notify/*`), расписание и рассылку ведёт воркер. Здесь только экраны и кнопки: подменю тайтла, ввод времени (Pro) и сообщения-события
// `diary.notify_release` / `diary.notify_reminder`. Тот же API использует будущий сайт.

import (
	"context"
	"fmt"
	"strconv"
	"strings"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

const (
	topicNotifyRelease  = "diary.notify_release"
	topicNotifyReminder = "diary.notify_reminder"
	featureCustomLead   = "diary.notify_custom_lead"
)

// appendNotify добавляет кнопку «Уведомления» в карточку: у завершённого тайтла подписываться не на что.
func appendNotify(lang string, rows [][]Button, c cardData, id, back string) [][]Button {
	if c.ID <= 0 || c.ReleaseStatus == "released" || (c.Media == manga && !c.Chapters) { // за главами следим, только пока включён их источник
		return rows
	}
	return append(rows, row(btn(i18n.T(lang, "diary.btn_notify"), actNotifyMenu, id, back)))
}

// plural выбирает форму слова по числу: 1 минуту, 2 минуты, 5 минут.
func plural(n int, one, few, many string) string {
	n = max(n, 0)
	switch {
	case n%100 >= 11 && n%100 <= 14:
		return many
	case n%10 == 1:
		return one
	case n%10 >= 2 && n%10 <= 4:
		return few
	}
	return many
}

// counted — «3 часа», «1 hour»: число со словом. Формы русского слова — для 1, 2 и 5, английского — единственное и множественное число.
func counted(lang string, n int, ru [3]string, en [2]string) string {
	word := plural(n, ru[0], ru[1], ru[2])
	if lang != i18n.Default {
		word = en[1]
		if n == 1 {
			word = en[0]
		}
	}
	return fmt.Sprintf("%d %s", n, word)
}

// humanMinutes — «15 минут», «1 час 25 минут», «3 часа».
func humanMinutes(lang string, n int) string {
	h, m := n/60, n%60
	var parts []string
	if h > 0 {
		parts = append(parts, counted(lang, h, [3]string{"час", "часа", "часов"}, [2]string{"hour", "hours"}))
	}
	if m > 0 || h == 0 {
		parts = append(parts, counted(lang, m, [3]string{"минуту", "минуты", "минут"}, [2]string{"minute", "minutes"}))
	}
	return strings.Join(parts, " ")
}

// leadText — когда придёт уведомление: «за 15 минут до выхода» или «в момент выхода».
func leadText(lang string, minutes int32) string {
	if minutes == 0 {
		return i18n.T(lang, "diary.notify_lead_exact")
	}
	return i18n.T(lang, "diary.notify_lead_before", "when", humanMinutes(lang, int(minutes)))
}

// ---------- подменю тайтла ----------

// notifyTitle — о чём меню: название, раздел и последняя глава манги.
func (b *Bot) notifyTitle(ctx context.Context, id int64) notifySubject {
	t, err := b.api.Title(ctx, id)
	if err != nil || t == nil {
		return notifySubject{}
	}
	return notifySubject{Name: t.Title.Name, Media: mediaOf(t.Title.Manga), Latest: t.Title.LatestChapter}
}

func (b *Bot) showNotifyMenu(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	st, err := b.api.NotifyTitle(ctx, id)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, "m"))
		return ""
	}
	b.render(ctx, s, cur, notifyMenuView(s.Lang, b.notifyTitle(ctx, id), st, strconv.FormatInt(id, 10), back))
	return ""
}

// setNotify переключает подписку на целевое значение (повтор нажатия даёт то же состояние); withDub != nil меняет абзац об озвучке.
func (b *Bot) setNotify(ctx context.Context, s *botmw.Session, cur msgRef, id int64, withDub *bool, on bool, back string) string {
	var err error
	if on {
		_, err = b.api.NotifySubscribe(ctx, id, withDub)
	} else {
		err = b.api.NotifyUnsubscribe(ctx, id)
	}
	if err != nil {
		if ae, ok := apiclient.AsAPIError(err); ok {
			switch ae.Code {
			case "limit_exceeded", "feature_disabled":
				b.render(ctx, s, cur, b.limitView(ctx, s, ae, back))
				return ""
			case "conflict":
				return i18n.T(s.Lang, "diary.notify_cannot")
			case "not_found":
				return i18n.T(s.Lang, "diary.err_not_found")
			}
		}
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	if msg := b.showNotifyMenu(ctx, s, cur, id, back); msg != "" {
		return msg
	}
	switch {
	case withDub != nil:
		return ""
	case on:
		return i18n.T(s.Lang, "diary.notify_subscribed")
	}
	return i18n.T(s.Lang, "diary.notify_unsubscribed")
}

// askLead просит ввести время. Не Pro — API ответит `feature_disabled`, бот покажет общий экран «Купить Pro».
func (b *Bot) askLead(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	st, err := b.api.NotifyTitle(ctx, id)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, "m"))
		return ""
	}
	if !st.Settings.CustomLeadAllowed {
		ae := &apiclient.APIError{Status: 403, Code: "feature_disabled", Extra: map[string]any{"feature": featureCustomLead}}
		b.render(ctx, s, cur, b.limitView(ctx, s, ae, "n."+strconv.FormatInt(id, 10)+"."+back))
		return ""
	}
	ref := b.render(ctx, s, cur, leadPromptView(s.Lang, st, strconv.FormatInt(id, 10), back, ""))
	_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmLead, MsgID: ref.ID, TitleID: id, Back: back})
	return ""
}

// saveLead: пришёл текст времени. Разбор делает API: непонятный текст — подсказка формата, ожидание сохраняется.
func (b *Bot) saveLead(ctx context.Context, s *botmw.Session, m *models.Message, fsm FSM, text string) {
	b.screen().Forget(ctx, s.ChatID, m.ID)
	cur := b.liveOr(ctx, s, fsm.MsgID)
	_, err := b.api.NotifySetLead(ctx, text)
	if err != nil {
		if ae, ok := apiclient.AsAPIError(err); ok {
			switch ae.Code {
			case "invalid_payload":
				st, serr := b.api.NotifyTitle(ctx, fsm.TitleID)
				if serr != nil {
					b.render(ctx, s, cur, b.failView(s, serr, "m"))
					return
				}
				b.render(ctx, s, cur, leadPromptView(s.Lang, st, strconv.FormatInt(fsm.TitleID, 10), fsm.Back, i18n.T(s.Lang, "diary.notify_lead_bad")))
				return
			case "feature_disabled":
				_ = b.store.ClearFSM(ctx, s.TelegramID)
				b.render(ctx, s, cur, b.limitView(ctx, s, ae, "m"))
				return
			}
		}
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.render(ctx, s, cur, b.failView(s, err, "m"))
		return
	}
	b.showNotifyMenu(ctx, s, cur, fsm.TitleID, fsm.Back)
}

// notifyOpen — «Перейти в дневник» из уведомления: реакция фиксируется в API, дальше обычная карточка тайтла.
func (b *Bot) notifyOpen(ctx context.Context, s *botmw.Session, cur msgRef, delivery, title int64) string {
	if _, err := b.api.NotifyAck(ctx, delivery, apiclient.AckActionOpen); err != nil && !apiclient.IsCode(err, "not_found") {
		b.log.Warn("notify ack failed", "request_id", s.RequestID, "err", err)
	}
	return b.showCard(ctx, s, cur, title, "m", cardOpts{})
}

// notifyOff — «Отписаться» из уведомления: API снимает подписку и запоминает реакцию, бот удаляет сообщение.
func (b *Bot) notifyOff(ctx context.Context, s *botmw.Session, cur msgRef, delivery int64) string {
	if _, err := b.api.NotifyAck(ctx, delivery, apiclient.AckActionUnsubscribe); err != nil && !apiclient.IsCode(err, "not_found") {
		b.log.Warn("notify unsubscribe failed", "request_id", s.RequestID, "err", err)
		return i18n.T(s.Lang, "diary.source_busy")
	}
	if _, err := b.tg.DeleteMessage(ctx, &bot.DeleteMessageParams{ChatID: s.ChatID, MessageID: cur.ID}); err != nil {
		b.log.Debug("notification not deleted (too old?)", "err", err)
	}
	return i18n.T(s.Lang, "diary.notify_unsubscribed")
}

// ---------- сообщения-события ----------

// notifyData — данные события diary.notify_release.
type notifyData struct {
	DeliveryID int64   `json:"delivery_id"`
	TitleID    int64   `json:"title_id"`
	Name       string  `json:"name"`
	Episode    float64 `json:"episode"`
	// Episodes — все номера серий, которые вышли одним сообщением (одна запись — обычное уведомление).
	Episodes      []float64 `json:"episodes"`
	Phase         string    `json:"phase"` // before — серия ещё не вышла; released — уже вышла
	MinutesBefore int       `json:"minutes_before"`
	IsFinal       bool      `json:"is_final"`
	Dub           *struct {
		At time.Time `json:"at"`
	} `json:"dub"`
	ChatID int64  `json:"chat_id"`
	Lang   string `json:"lang"`
	Tz     string `json:"tz"`
	// Media — раздел: у манги «серия» — это глава, и она всегда уже вышла.
	Media apiclient.MediaType `json:"media"`
}

// withApp ставит первой кнопку, открывающую тайтл в миниаппе. Номер уведомления едет в ссылке: сайт отметит, что человек откликнулся, и
// напоминание не придёт. Миниапп не включён — сообщение остаётся как есть.
func (b *Bot) withApp(ctx context.Context, lang string, v View, titleID, deliveryID int64) View {
	var extra []string
	if deliveryID > 0 {
		extra = append(extra, "d"+strconv.FormatInt(deliveryID, 10))
	}
	if url := b.mw.AppLink(ctx, "anime-"+strconv.FormatInt(titleID, 10), extra...); url != "" {
		v.Rows = append([][]Button{row(Button{Text: i18n.T(lang, "diary.btn_app"), URL: url})}, v.Rows...)
	}
	return v
}

// sendNotice отправляет уведомление в чат: ограничитель скорости общий с уведомлениями об озвучке. Заблокированный бот — не ошибка.
func (b *Bot) sendNotice(ctx context.Context, chatID int64, v View, eventID string, env string) error {
	b.dubs.wait(ctx)
	v = View(b.screen().Prepare(spa.View(v))) // шорткоды эмодзи и иконки кнопок
	_, err := b.tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: chatID, Text: v.Text, ReplyMarkup: spa.View(v).Markup()})
	if err != nil {
		if isBlocked(err) {
			b.log.Info("notification not delivered: the user blocked the bot", "id", eventID)
			b.reportBlocked(ctx, chatID)
			return nil
		}
		if b.dedup != nil {
			_ = b.dedup.Forget(ctx, env) // временный сбой: событие придёт снова
		}
		return err
	}
	return nil
}

// reportBlocked сообщает API, что пользователю написать нельзя: отказ доставки не всегда сопровождается `my_chat_member`, а сайт и воркер
// опираются на состояние в хабе (`bot_reachable`). В личном чате идентификатор чата равен идентификатору пользователя в Telegram. Сбой не критичен.
func (b *Bot) reportBlocked(ctx context.Context, chatID int64) {
	req := apiclient.BotStateRequest{Event: apiclient.BotEventBlocked, ChatId: &chatID}
	if _, err := b.api.BotState(apiclient.WithUser(ctx, chatID), req); err != nil {
		b.log.Warn("could not report the blocked bot", "chat", chatID, "err", err)
	}
}

// routeNotify выполняет кнопки группы «уведомления о выходе серий»; ok=false — это кнопка другой группы.
func (b *Bot) routeNotify(ctx context.Context, s *botmw.Session, cur msgRef, cb callback) (toast string, ok bool) {
	switch cb.Action {
	case actNotifyAll:
		b.showNotifyAll(ctx, s, cur)
		return "", true
	case actNotifyMenu:
		return b.showNotifyMenu(ctx, s, cur, cb.TitleID(0), cb.Arg(1)), true
	case actNotifySet:
		if cb.TitleID(0) == 0 || !cb.IsFlag(1) {
			return staleToast(s), true
		}
		return b.setNotify(ctx, s, cur, cb.TitleID(0), nil, cb.Arg(1) == "1", cb.Arg(2)), true
	case actNotifyDub:
		if cb.TitleID(0) == 0 || !cb.IsFlag(1) {
			return staleToast(s), true
		}
		on := cb.Arg(1) == "1"
		return b.setNotify(ctx, s, cur, cb.TitleID(0), &on, true, cb.Arg(2)), true
	case actNotifyLead:
		return b.askLead(ctx, s, cur, cb.TitleID(0), cb.Arg(1)), true
	case actNotifyOpen:
		delivery, ok := cb.Int(0)
		if !ok || cb.TitleID(1) == 0 {
			return staleToast(s), true
		}
		return b.notifyOpen(ctx, s, cur, int64(delivery), cb.TitleID(1)), true
	case actNotifyOff:
		delivery, ok := cb.Int(0)
		if !ok {
			return staleToast(s), true
		}
		return b.notifyOff(ctx, s, cur, int64(delivery)), true
	default:
		return "", false
	}
}

// showNotifyAll — единое окно уведомлений: все тайтлы, на которые включены уведомления о выходе серий и/или о русской озвучке.
func (b *Bot) showNotifyAll(ctx context.Context, s *botmw.Session, cur msgRef) {
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	subs, err := b.api.NotifySubscriptions(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	// подписок на озвучку может не быть вовсе (функция выключена: API отвечает not_found) — это не ошибка
	dubs, err := b.api.DubSubscriptions(ctx)
	if err != nil {
		if !apiclient.IsCode(err, "not_found") {
			b.render(ctx, s, cur, b.failView(s, err, ""))
			return
		}
		dubs = nil
	}
	b.render(ctx, s, cur, notifyAllView(s.Lang, subs, dubs))
}
