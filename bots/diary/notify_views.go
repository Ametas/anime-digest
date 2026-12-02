package main

// Экраны уведомлений: подменю тайтла, приглашение ввести время, единое окно «все уведомления» и сами сообщения-события.
// Логика (API, кнопки, события) — notify.go; здесь только сборка экранов.

import (
	"strconv"
	"strings"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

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
