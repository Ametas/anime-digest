package main

// Экраны уведомлений: подменю тайтла, приглашение ввести время, единое окно «все уведомления» и сами сообщения-события.
// Логика (API, кнопки, события) — notify.go; здесь только сборка экранов.

import (
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// notifySubject — тайтл, о котором меню уведомлений.
type notifySubject struct {
	Name   string
	Media  apiclient.MediaType
	Latest *apiclient.LatestChapter
}

// chapterMenuView — то же меню у манги: выбирать нечего, кроме «сообщать или нет». Глава приходит, когда уже вышла, поэтому времени «за N минут» нет.
func chapterMenuView(lang string, of notifySubject, st *apiclient.TitleNotify, id, back string) View {
	t := kvTable{Head: i18n.T(lang, "diary.notify_title", "name", spa.Truncate(of.Name, 80))}
	state := toggleIcon(st.Subscribed)
	if !st.Available {
		state = i18n.T(lang, "diary.notify_chapters_none")
		if st.UnavailableReason != nil && *st.UnavailableReason == "finished" {
			state = i18n.T(lang, "diary.notify_row_finished_manga")
		}
	}
	t.Add(i18n.T(lang, "diary.notify_row_series_manga"), state)
	if of.Latest != nil {
		t.Add(i18n.T(lang, "diary.notify_row_latest"), dubEpisode(of.Latest.Number)+" · "+i18n.Date(lang, of.Latest.At))
	}
	note := i18n.T(lang, "diary.notify_chapters_note")
	v := View{Text: spa.FitText(t.Text()+"\n\n"+note, maxText), Rich: t.Rich() + spa.RichParagraph(note)}
	// отключить можно и тогда, когда подписаться заново уже нельзя
	if st.Available || st.Subscribed {
		v.Rows = append(v.Rows, row(toggleButton(i18n.T(lang, "diary.btn_notify_series_manga"), st.Subscribed,
			cbData(actNotifySet, id, "1", back), cbData(actNotifySet, id, "0", back))))
	}
	return v
}

// notifyMenuView — меню уведомлений тайтла: таблица «что включено» (у строки свой эмодзи, состояние — эмодзи выключателя) и под ней
// выключатели тех же настроек и выбор времени.
func notifyMenuView(lang string, of notifySubject, st *apiclient.TitleNotify, id, back string) View {
	if of.Media == manga {
		return chapterMenuView(lang, of, st, id, back)
	}
	t := kvTable{Head: i18n.T(lang, "diary.notify_title", "name", spa.Truncate(of.Name, 80))}
	series := toggleIcon(st.Subscribed)
	if !st.Available {
		series = i18n.T(lang, "diary.notify_row_finished")
	}
	t.Add(i18n.T(lang, "diary.notify_row_series"), series)
	t.Add(i18n.T(lang, "diary.notify_row_time"), leadText(lang, st.Settings.LeadMinutes))
	if st.DubAvailable {
		t.Add(i18n.T(lang, "diary.notify_row_dub"), toggleIcon(st.DubSubscribed))
		if st.Subscribed {
			t.Add(i18n.T(lang, "diary.notify_row_withdub"), toggleIcon(st.WithDub))
		}
	}
	text := t.Text()
	rich := t.Rich()
	if !st.Settings.CustomLeadAllowed {
		note := i18n.T(lang, "diary.notify_time_free")
		text += "\n\n" + note
		rich += spa.RichParagraph(note)
	}
	v := View{Text: spa.FitText(text, maxText), Rich: rich}
	if st.Available {
		v.Rows = append(v.Rows, row(toggleButton(i18n.T(lang, "diary.btn_notify_series"), st.Subscribed,
			cbData(actNotifySet, id, "1", back), cbData(actNotifySet, id, "0", back))))
	}
	if st.Subscribed && st.DubAvailable {
		v.Rows = append(v.Rows, row(toggleButton(i18n.T(lang, "diary.btn_notify_withdub"), st.WithDub,
			cbData(actNotifyDub, id, "1", back), cbData(actNotifyDub, id, "0", back))))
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
	return i18n.T(lang, "diary.notify_date_at", "date", i18n.Day(lang, l), "time", l.Format("15:04"))
}

// seriesText — «серия 8» или, когда вышло сразу несколько серий одного тайтла, «серии 8 и 9» / «серии 8–10» / «серии 8, 10, 11».
// Склейка делается в API (одно сообщение на тайтл), здесь только запись номеров.
func seriesText(lang string, d notifyData) string {
	eps := d.Episodes
	if len(eps) < 2 {
		return words(lang, d.Media, "diary.notify_series_one", "n", dubEpisode(d.Episode))
	}
	sorted := append([]float64(nil), eps...)
	sort.Float64s(sorted)
	whole := true
	for i, e := range sorted {
		whole = whole && e == float64(int64(e)) && (i == 0 || e == sorted[i-1]+1)
	}
	var n string
	switch {
	case whole && len(sorted) > 2:
		n = dubEpisode(sorted[0]) + "–" + dubEpisode(sorted[len(sorted)-1])
	case len(sorted) == 2:
		n = dubEpisode(sorted[0]) + " " + i18n.T(lang, "diary.notify_and") + " " + dubEpisode(sorted[1])
	default:
		parts := make([]string, len(sorted))
		for i, e := range sorted {
			parts[i] = dubEpisode(e)
		}
		n = strings.Join(parts, ", ")
	}
	return words(lang, d.Media, "diary.notify_series_many", "n", n)
}

func releaseNotifyView(d notifyData, now time.Time) View {
	lang := d.Lang
	if lang == "" {
		lang = "ru"
	}
	variant := int(d.DeliveryID % notifyVariants)
	args := []any{"name", spa.Truncate(d.Name, 80), "series", seriesText(lang, d), "when", humanMinutes(lang, d.MinutesBefore)}
	key := "diary.notify_before_"
	if d.Phase == "released" {
		key = "diary.notify_released_"
	}
	text := words(lang, d.Media, key+strconv.Itoa(variant), args...)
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
		Text: words(lang, d.Media, "diary.notify_reminder", "name", spa.Truncate(d.Name, 80), "episode", dubEpisode(d.Episode)),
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
	limits := []string{}
	if subs != nil {
		limits = append(limits, i18n.T(lang, "diary.notify_all_series", "used", subs.Used, "limit", limitText(lang, subs.Limit)))
	}
	if dubs != nil {
		limits = append(limits, i18n.T(lang, "diary.notify_all_dub", "used", dubs.Used, "limit", limitText(lang, dubs.Limit)))
	}
	title := "diary.notify_all_title"
	if dubs == nil {
		title = "diary.notify_all_title_series" // озвучка выключена: легенду про неё не показываем
	}
	text := strings.Join(append([]string{i18n.T(lang, title)}, limits...), "\n")
	if len(order) == 0 {
		text += "\n\n" + i18n.T(lang, "diary.notify_all_empty")
	}
	v := View{Text: spa.FitText(text, maxText)}

	// таблица для Rich: название кнопкой, затем по столбцу на каждый вид уведомления (озвучки в таблице нет, пока функция выключена)
	cols := 2
	if dubs != nil {
		cols = 3
	}
	table := [][]spa.RichCell{
		{{Text: i18n.T(lang, "diary.notify_all_head"), Colspan: cols, Bold: true}},
		{{Text: i18n.T(lang, "diary.col_name"), Header: true}, {Text: i18n.T(lang, "diary.notify_col_series"), Header: true}},
	}
	if dubs != nil {
		table[1] = append(table[1], spa.RichCell{Text: i18n.T(lang, "diary.notify_col_dub"), Header: true})
	}
	for _, id := range order {
		e := byID[id]
		marks := ""
		if e.serie {
			marks += ":notify:"
		}
		if e.dub {
			marks += ":dub:"
		}
		data := []string{strconv.FormatInt(id, 10), "na"}
		v.ClassicOnly = append(v.ClassicOnly, row(btn(marks+" "+spa.Truncate(e.name, 40), actNotifyMenu, data...)))
		cells := []spa.RichCell{buttonCell(btn(spa.Truncate(e.name, 40), actNotifyMenu, data...)), textCell(toggleIcon(e.serie))}
		if dubs != nil {
			cells = append(cells, textCell(toggleIcon(e.dub)))
		}
		table = append(table, cells)
	}
	if len(order) > 0 {
		v.Rich = spa.RichTable(table...)
	} else {
		v.Rich = spa.RichBoldParagraph(i18n.T(lang, "diary.notify_all_head"))
	}
	for _, l := range limits {
		v.Rich += spa.RichParagraph(l)
	}
	if len(order) == 0 {
		v.Rich += spa.RichParagraph(i18n.T(lang, "diary.notify_all_empty"))
	}
	return v
}

// limitText — «из 15» или «без предела».
func limitText(lang string, limit *int64) string {
	if limit == nil {
		return i18n.T(lang, "diary.limit_none")
	}
	return strconv.FormatInt(*limit, 10)
}
