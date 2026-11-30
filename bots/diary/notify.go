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
	if c.ID <= 0 || c.ReleaseStatus == "released" {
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

// humanMinutes — «15 минут», «1 час 25 минут», «3 часа».
func humanMinutes(n int) string {
	h, m := n/60, n%60
	var parts []string
	if h > 0 {
		parts = append(parts, fmt.Sprintf("%d %s", h, plural(h, "час", "часа", "часов")))
	}
	if m > 0 || h == 0 {
		parts = append(parts, fmt.Sprintf("%d %s", m, plural(m, "минуту", "минуты", "минут")))
	}
	return strings.Join(parts, " ")
}

// leadText — когда придёт уведомление: «за 15 минут до выхода» или «в момент выхода».
func leadText(lang string, minutes int32) string {
	if minutes == 0 {
		return i18n.T(lang, "diary.notify_lead_exact")
	}
	return i18n.T(lang, "diary.notify_lead_before", "when", humanMinutes(int(minutes)))
}

// ---------- подменю тайтла ----------

func notifyMenuView(lang, name string, st *apiclient.TitleNotify, id, back string) View {
	lines := []string{i18n.T(lang, "diary.notify_title", "name", spa.Truncate(name, 80)), ""}
	switch {
	case !st.Available:
		lines = append(lines, i18n.T(lang, "diary.notify_finished"))
	case st.Subscribed:
		lines = append(lines, i18n.T(lang, "diary.notify_state_on"))
	default:
		lines = append(lines, i18n.T(lang, "diary.notify_state_off"))
	}
	lines = append(lines, i18n.T(lang, "diary.notify_time", "lead", leadText(lang, st.Settings.LeadMinutes)))
	if !st.Settings.CustomLeadAllowed {
		lines = append(lines, i18n.T(lang, "diary.notify_time_free"))
	}
	if st.Subscribed && st.DubAvailable {
		state := i18n.T(lang, "diary.state_off")
		if st.WithDub {
			state = i18n.T(lang, "diary.state_on")
		}
		lines = append(lines, i18n.T(lang, "diary.notify_dub_para", "state", state))
	}
	v := View{Text: spa.FitText(strings.Join(lines, "\n"), maxText)}
	if st.Available {
		if st.Subscribed {
			off := btn(i18n.T(lang, "diary.btn_rel_off"), actNotifySet, id, "0", back)
			v.Rows = append(v.Rows, row(off))
		} else {
			on := btn(i18n.T(lang, "diary.btn_rel_on"), actNotifySet, id, "1", back)
			on.Style = stylePrimary
			v.Rows = append(v.Rows, row(on))
		}
	}
	if st.Subscribed && st.DubAvailable {
		target, key := "1", "diary.btn_notify_dub_on"
		if st.WithDub {
			target, key = "0", "diary.btn_notify_dub_off"
		}
		v.Rows = append(v.Rows, row(btn(i18n.T(lang, key), actNotifyDub, id, target, back)))
	}
	if st.DubAvailable {
		v.Rows = append(v.Rows, row(dubButton(lang, id, st.DubSubscribed, back)))
	}
	// выбор времени: кнопка есть у всех, но Free откроется предложением Pro (решает API, бот только показывает ответ)
	v.Rows = append(v.Rows, row(btn(i18n.T(lang, "diary.btn_notify_lead"), actNotifyLead, id, back)))
	return v
}

// leadPromptView — приглашение ввести время. В подвале — явный формат «1 час 25 минут» и допустимые записи.
func leadPromptView(lang string, st *apiclient.TitleNotify, id, back, hint string) View {
	text := i18n.T(lang, "diary.notify_lead_prompt", "lead", leadText(lang, st.Settings.LeadMinutes))
	if hint != "" {
		text = hint + "\n\n" + text
	}
	return simpleView(spa.FitText(text, maxText), row(btn(i18n.T(lang, "diary.btn_cancel"), actNotifyMenu, id, back)))
}

func (b *Bot) notifyName(ctx context.Context, id int64) string {
	if t, err := b.api.Title(ctx, id); err == nil && t != nil {
		return t.Title.Name
	}
	return ""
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
	b.render(ctx, s, cur, notifyMenuView(s.Lang, b.notifyName(ctx, id), st, strconv.FormatInt(id, 10), back))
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

// saveLead: пришёл текст времени. Разбор делает API: непонятный текст — подсказка формата из его ответа, ожидание сохраняется.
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
				b.render(ctx, s, cur, leadPromptView(s.Lang, st, strconv.FormatInt(fsm.TitleID, 10), fsm.Back, ae.Detail))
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
	DeliveryID    int64   `json:"delivery_id"`
	TitleID       int64   `json:"title_id"`
	Name          string  `json:"name"`
	Episode       float64 `json:"episode"`
	Phase         string  `json:"phase"` // before — серия ещё не вышла; released — уже вышла
	MinutesBefore int     `json:"minutes_before"`
	IsFinal       bool    `json:"is_final"`
	Dub           *struct {
		At time.Time `json:"at"`
	} `json:"dub"`
	ChatID int64  `json:"chat_id"`
	Lang   string `json:"lang"`
	Tz     string `json:"tz"`
}

// notifyVariants — сколько вариантов фразы у каждого вида уведомления: вариант выбирается по номеру уведомления (повтор события даёт тот же текст).
const notifyVariants = 3

// clockText — время озвучки по часовому поясу пользователя: «21:30» сегодня, иначе «02.12 в 21:30».
func clockText(lang string, at time.Time, tz string, now time.Time) string {
	loc, err := time.LoadLocation(tz)
	if err != nil || tz == "" {
		loc = time.UTC
	}
	l, n := at.In(loc), now.In(loc)
	if l.Format("2006-01-02") == n.Format("2006-01-02") {
		return i18n.T(lang, "diary.notify_today_at", "time", l.Format("15:04"))
	}
	return i18n.T(lang, "diary.notify_date_at", "date", l.Format("02.01"), "time", l.Format("15:04"))
}

func releaseNotifyView(d notifyData, now time.Time) View {
	lang := d.Lang
	if lang == "" {
		lang = "ru"
	}
	variant := int(d.DeliveryID % notifyVariants)
	args := []any{"name", spa.Truncate(d.Name, 80), "episode", dubEpisode(d.Episode), "when", humanMinutes(d.MinutesBefore)}
	key := "diary.notify_before_"
	if d.Phase == "released" {
		key = "diary.notify_released_"
	}
	text := i18n.T(lang, key+strconv.Itoa(variant), args...)
	if d.IsFinal {
		text += "\n" + i18n.T(lang, "diary.notify_final")
	}
	if d.Dub != nil {
		if d.Dub.At.After(now) {
			text += "\n" + i18n.T(lang, "diary.notify_dub_soon", "when", clockText(lang, d.Dub.At, d.Tz, now))
		} else {
			text += "\n" + i18n.T(lang, "diary.notify_dub_out")
		}
	}
	delivery, title := strconv.FormatInt(d.DeliveryID, 10), strconv.FormatInt(d.TitleID, 10)
	return View{
		Text: text,
		Rows: [][]Button{
			row(btn(i18n.T(lang, "diary.btn_notify_open"), actNotifyOpen, delivery, title)),
			row(btn(i18n.T(lang, "diary.btn_notify_unsub"), actNotifyOff, delivery)),
		},
	}
}

func reminderView(d notifyData) View {
	lang := d.Lang
	if lang == "" {
		lang = "ru"
	}
	delivery, title := strconv.FormatInt(d.DeliveryID, 10), strconv.FormatInt(d.TitleID, 10)
	return View{
		Text: i18n.T(lang, "diary.notify_reminder", "name", spa.Truncate(d.Name, 80), "episode", dubEpisode(d.Episode)),
		Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_notify_open"), actNotifyOpen, delivery, title))},
	}
}

// sendNotice отправляет уведомление в чат: ограничитель скорости общий с уведомлениями об озвучке. Заблокированный бот — не ошибка.
func (b *Bot) sendNotice(ctx context.Context, chatID int64, v View, eventID string, env string) error {
	b.dubs.wait(ctx)
	v = View(b.screen().Prepare(spa.View(v))) // шорткоды эмодзи и иконки кнопок
	_, err := b.tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: chatID, Text: v.Text, ReplyMarkup: spa.View(v).Markup()})
	if err != nil {
		if isBlocked(err) {
			b.log.Info("notification not delivered: the user blocked the bot", "id", eventID)
			return nil
		}
		if b.dedup != nil {
			_ = b.dedup.Forget(ctx, env) // временный сбой: событие придёт снова
		}
		return err
	}
	return nil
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

// notifyAllView — список тайтлов с отметками: :notify: — выход серий, :dub: — русская озвучка. Строка открывает меню уведомлений тайтла.
func notifyAllView(lang string, subs *apiclient.Subscriptions, dubs *apiclient.DubSubscriptions) View {
	type entry struct {
		id    int64
		name  string
		serie bool
		dub   bool
	}
	var order []int64
	byID := map[int64]*entry{}
	add := func(t apiclient.TitleBrief) *entry {
		if e, ok := byID[t.Id]; ok {
			return e
		}
		e := &entry{id: t.Id, name: t.Name}
		byID[t.Id] = e
		order = append(order, t.Id)
		return e
	}
	if subs != nil {
		for _, it := range subs.Items {
			add(it.Title).serie = true
		}
	}
	if dubs != nil {
		for _, it := range dubs.Items {
			add(it.Title).dub = true
		}
	}
	text := i18n.T(lang, "diary.notify_all_title")
	if subs != nil {
		text += "\n" + i18n.T(lang, "diary.notify_all_series", "used", subs.Used, "limit", limitText(subs.Limit))
	}
	if dubs != nil {
		text += "\n" + i18n.T(lang, "diary.notify_all_dub", "used", dubs.Used, "limit", limitText(dubs.Limit))
	}
	if len(order) == 0 {
		text += "\n\n" + i18n.T(lang, "diary.notify_all_empty")
	}
	v := View{Text: spa.FitText(text, maxText)}
	for _, id := range order {
		e := byID[id]
		marks := ""
		if e.serie {
			marks += ":notify:"
		}
		if e.dub {
			marks += ":dub:"
		}
		v.Rows = append(v.Rows, row(btn(marks+" "+spa.Truncate(e.name, 40), actNotifyMenu, strconv.FormatInt(id, 10), "na")))
	}
	return v
}

// limitText — «из 15» или «без предела».
func limitText(limit *int64) string {
	if limit == nil {
		return i18n.T("ru", "diary.limit_none")
	}
	return strconv.FormatInt(*limit, 10)
}
