package main

import (
	"fmt"
	"strings"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// Button и View — общие типы экранов (libs/go/spa): слой экранов чистый (данные → экран), поэтому тестируется без Telegram.
type (
	Button = spa.Button
	View   = spa.View
)

func btn(text, action string, args ...string) Button {
	return Button{Text: text, Data: cbData(action, args...)}
}
func urlBtn(text, url string) Button { return Button{Text: text, URL: url} }
func row(b ...Button) []Button       { return b }

func backTo(lang, action string) []Button {
	return row(btn(i18n.T(lang, "hub.btn_back"), action))
}

func toMenu(lang string) []Button { return row(btn(i18n.T(lang, "hub.btn_menu"), actMenu)) }

// formatDate — дата в часовом поясе пользователя (при неизвестном поясе — UTC).
func formatDate(lang string, t time.Time, tz string) string {
	loc := time.UTC
	if l, err := time.LoadLocation(tz); err == nil {
		loc = l
	}
	return i18n.Date(lang, t.In(loc))
}

func menuView(lang, from string) View {
	text := i18n.T(lang, "hub.menu_title")
	if from != "" {
		text = i18n.T(lang, "hub.from_bot", "bot", from) + "\n\n" + text
	}
	return View{Text: text, Rows: [][]Button{
		row(btn(i18n.T(lang, "hub.btn_bots"), actBots), btn(i18n.T(lang, "hub.btn_plan"), actPlan)),
		row(btn(i18n.T(lang, "hub.btn_pro"), actPro), btn(i18n.T(lang, "hub.btn_friends"), actFriends)),
		row(btn(i18n.T(lang, "hub.btn_settings"), actSettings), btn(i18n.T(lang, "hub.btn_help"), actHelp)),
	}}
}

// botWords — название и описание бота. В реестре они русские, поэтому на другом языке берём свои, а чего нет в каталоге, не показываем.
func botWords(lang string, b apiclient.BotInfo) (name, desc string) {
	if lang == i18n.Default {
		if b.Description != nil {
			desc = *b.Description
		}
		return b.Name, desc
	}
	name, ok := i18n.Find(lang, "hub.bot_"+b.Code+"_name")
	if !ok {
		name = b.Code
	}
	desc, _ = i18n.Find(lang, "hub.bot_"+b.Code+"_desc")
	return name, desc
}

func botsView(lang string, bots []apiclient.BotInfo) View {
	if len(bots) == 0 {
		return View{Text: i18n.T(lang, "hub.bots_empty"), Rows: [][]Button{toMenu(lang)}}
	}
	lines := []string{i18n.T(lang, "hub.bots_title")}
	var buttons []Button
	for _, b := range bots {
		name, desc := botWords(lang, b)
		if desc != "" {
			desc = " — " + desc
		}
		lines = append(lines, i18n.T(lang, "hub.bots_line", "name", name, "description", desc))
		if b.Url != nil && *b.Url != "" {
			buttons = append(buttons, urlBtn(name, *b.Url))
		}
	}
	v := View{Text: strings.Join(lines, "\n")}
	for i := 0; i < len(buttons); i += 2 {
		end := min(i+2, len(buttons))
		v.Rows = append(v.Rows, buttons[i:end])
	}
	v.Rows = append(v.Rows, toMenu(lang))
	return v
}

// featureName — название функции тарифа. Описания из базы русские и подробнее, на другом языке берём название по ключу.
func featureName(lang, key string, description *string) string {
	if lang == i18n.Default && description != nil && *description != "" {
		return *description
	}
	return botmw.FeatureName(lang, key)
}

func ptr(v *int64) int64 {
	if v == nil {
		return 0
	}
	return *v
}

// featureValue — значение фичи пользователя: «12 из 300», «без ограничений», «недоступно».
func featureValue(lang string, f apiclient.FeatureState) string {
	switch {
	case !f.Enabled:
		return i18n.T(lang, "hub.val_off")
	case f.Kind != "limit":
		return i18n.T(lang, "hub.val_on")
	case f.Limit == nil:
		return i18n.T(lang, "hub.val_unlimited")
	default:
		return i18n.T(lang, "hub.val_used_of", "used", ptr(f.Used), "limit", *f.Limit)
	}
}

func planView(lang string, ent *apiclient.Entitlements, tz string) View {
	p := ent.Plan
	lines := []string{i18n.T(lang, "hub.plan_title", "plan", p.Name)}
	switch {
	case p.EndsAt != nil:
		lines = append(lines, i18n.T(lang, "hub.plan_until", "date", formatDate(lang, *p.EndsAt, tz)))
	case p.Code != "free":
		lines = append(lines, i18n.T(lang, "hub.plan_perpetual"))
	}
	paid := p.Source != nil && *p.Source == "payment"
	autoRenew := p.AutoRenew != nil && *p.AutoRenew
	if paid {
		lines = append(lines, i18n.T(lang, map[bool]string{true: "hub.plan_auto_on", false: "hub.plan_auto_off"}[autoRenew]))
	}
	if p.Code == "free" {
		lines = append(lines, i18n.T(lang, "hub.plan_free_hint"))
	}
	if len(ent.Features) > 0 {
		lines = append(lines, "", i18n.T(lang, "hub.plan_limits"))
		for _, f := range ent.Features {
			lines = append(lines, i18n.T(lang, "hub.feature_line", "name", featureName(lang, f.Key, f.Description), "value", featureValue(lang, f)))
		}
	}
	v := View{Text: strings.Join(lines, "\n")}
	switch {
	case p.Code == "free":
		v.Rows = append(v.Rows, row(btn(i18n.T(lang, "hub.btn_pro"), actPro)))
	case paid && autoRenew:
		v.Rows = append(v.Rows, row(btn(i18n.T(lang, "hub.btn_cancel"), actCancel)))
	case paid:
		v.Rows = append(v.Rows, row(btn(i18n.T(lang, "hub.btn_resume"), actResume)))
	}
	v.Rows = append(v.Rows, toMenu(lang))
	return v
}

// planFeatureLine — строка про фичу тарифа на витрине.
func planFeatureLine(lang string, f apiclient.PlanFeature) string {
	value := i18n.T(lang, "hub.val_on")
	switch {
	case !f.Enabled:
		value = i18n.T(lang, "hub.val_off")
	case f.Kind == "limit" && f.Limit == nil:
		value = i18n.T(lang, "hub.val_unlimited")
	case f.Kind == "limit":
		value = fmt.Sprint(*f.Limit)
	}
	return i18n.T(lang, "hub.feature_line", "name", featureName(lang, f.Key, f.Description), "value", value)
}

// paidPlans — планы с ненулевой ценой в порядке витрины.
func paidPlans(plans []apiclient.PlanInfo) []apiclient.PlanInfo {
	var out []apiclient.PlanInfo
	for _, p := range plans {
		if p.PriceStars > 0 {
			out = append(out, p)
		}
	}
	return out
}

func proView(lang string, plans []apiclient.PlanInfo, ent *apiclient.Entitlements) View {
	paid := paidPlans(plans)
	if len(paid) == 0 {
		return View{Text: i18n.T(lang, "hub.pro_none"), Rows: [][]Button{toMenu(lang)}}
	}
	lines := []string{i18n.T(lang, "hub.pro_title")}
	var buy [][]Button
	for _, p := range paid {
		days := int32(0)
		if p.PeriodDays != nil {
			days = *p.PeriodDays
		}
		lines = append(lines, "", i18n.T(lang, "hub.pro_plan_head", "name", p.Name, "price", p.PriceStars, "days", days))
		if len(p.Features) > 0 {
			lines = append(lines, i18n.T(lang, "hub.pro_features"))
			for _, f := range p.Features {
				lines = append(lines, planFeatureLine(lang, f))
			}
		}
		active := ent != nil && ent.Plan.Code == p.Code
		renewing := active && ent.Plan.AutoRenew != nil && *ent.Plan.AutoRenew
		if renewing {
			lines = append(lines, i18n.T(lang, "hub.pro_already", "plan", p.Name))
			continue
		}
		buy = append(buy, row(btn(i18n.T(lang, "hub.btn_buy", "name", p.Name, "price", p.PriceStars), actBuy, p.Code)))
	}
	lines = append(lines, "", i18n.T(lang, "hub.pro_auto"))
	v := View{Text: strings.Join(lines, "\n"), Rows: buy}
	v.Rows = append(v.Rows, toMenu(lang))
	return v
}

func invoiceView(lang string, inv *apiclient.Invoice, link string) View {
	days := int32(0)
	if inv.PeriodDays != nil {
		days = *inv.PeriodDays
	}
	return View{
		Text: i18n.T(lang, "hub.invoice_ready", "name", inv.PlanName, "price", inv.Amount, "days", days),
		Rows: [][]Button{
			row(urlBtn(i18n.T(lang, "hub.btn_pay", "price", inv.Amount), link)),
			backTo(lang, actPro),
		},
	}
}

func cancelConfirmView(lang, date string) View {
	return View{
		Text: i18n.T(lang, "hub.cancel_confirm", "date", date),
		Rows: [][]Button{
			row(btn(i18n.T(lang, "hub.btn_cancel_yes"), actCancel, "y")),
			backTo(lang, actPlan),
		},
	}
}

func friendsView(lang string, ref *apiclient.ReferralInfo, hubURL string) View {
	var lines []string
	if hubURL != "" {
		lines = append(lines, i18n.T(lang, "hub.friends_title"), i18n.T(lang, "hub.friends_link", "link", hubURL+"?start="+ref.StartParam))
	} else {
		lines = append(lines, i18n.T(lang, "hub.friends_title"), i18n.T(lang, "hub.friends_nolink", "code", ref.Code))
	}
	lines = append(lines, i18n.T(lang, "hub.friends_stats", "total", ref.InvitedTotal, "paid", ref.InvitedPaid))
	if ref.Reward.Enabled {
		lines = append(lines, i18n.T(lang, "hub.friends_reward", "days", ref.Reward.Days, "plan", ref.Reward.Plan))
	}
	return View{Text: strings.Join(lines, "\n"), Rows: [][]Button{toMenu(lang)}}
}

func quietValue(lang string, s apiclient.Settings) string {
	if s.QuietFrom == nil || s.QuietTo == nil {
		return i18n.T(lang, "hub.quiet_off")
	}
	return *s.QuietFrom + "–" + *s.QuietTo
}

func settingsView(lang string, p *apiclient.Profile, languages bool) View {
	s := p.Settings
	notif := i18n.T(lang, "hub.off")
	notifBtn := btn(i18n.T(lang, "hub.btn_notif_on"), actNotif, "1")
	if s.NotificationsEnabled {
		notif = i18n.T(lang, "hub.on")
		notifBtn = btn(i18n.T(lang, "hub.btn_notif_off"), actNotif, "0")
	}
	text := strings.Join([]string{
		i18n.T(lang, "hub.settings_title"),
		i18n.T(lang, "hub.set_tz", "value", p.Timezone),
		i18n.T(lang, "hub.set_digest", "value", s.DigestTime),
		i18n.T(lang, "hub.set_quiet", "value", quietValue(lang, s)),
		i18n.T(lang, "hub.set_notif", "value", notif),
		i18n.T(lang, "hub.set_dubs", "value", dubsLabel(lang, p.Dubs)),
	}, "\n")
	v := View{Text: text, Rows: [][]Button{
		row(btn(i18n.T(lang, "hub.btn_tz"), actTZ)),
		row(btn(i18n.T(lang, "hub.btn_digest"), actDigest), btn(i18n.T(lang, "hub.btn_quiet"), actQuiet)),
		row(notifBtn),
		row(btn(i18n.T(lang, "hub.btn_dubs"), actDubs)),
	}}
	if languages {
		v.Rows = append(v.Rows, row(btn(i18n.T(lang, "hub.btn_lang"), actLang)))
	}
	v.Rows = append(v.Rows, toMenu(lang))
	return v
}

// dubsChoices — выбор русской озвучки: как язык, показывать, не показывать.
var dubsChoices = []apiclient.Dubs{apiclient.DubsAuto, apiclient.DubsRu, apiclient.DubsNone}

func dubsLabel(lang string, d apiclient.Dubs) string { return i18n.T(lang, "hub.dubs_"+string(d)) }

func dubsView(lang string) View {
	v := View{Text: i18n.T(lang, "hub.dubs_title")}
	for _, d := range dubsChoices {
		v.Rows = append(v.Rows, row(btn(dubsLabel(lang, d), actDubs, string(d))))
	}
	v.Rows = append(v.Rows, backTo(lang, actSettings))
	return v
}

type tzOption struct{ Label, Name string }

// Распространённые часовые пояса. Названия проверяются API по базе Postgres; список покрыт тестом на корректность.
var commonTimezones = []tzOption{
	{"Калининград", "Europe/Kaliningrad"}, {"Москва", "Europe/Moscow"}, {"Самара", "Europe/Samara"},
	{"Екатеринбург", "Asia/Yekaterinburg"}, {"Омск", "Asia/Omsk"}, {"Новосибирск", "Asia/Novosibirsk"},
	{"Красноярск", "Asia/Krasnoyarsk"}, {"Иркутск", "Asia/Irkutsk"}, {"Якутск", "Asia/Yakutsk"},
	{"Владивосток", "Asia/Vladivostok"}, {"Магадан", "Asia/Magadan"}, {"Камчатка", "Asia/Kamchatka"},
	{"Киев", "Europe/Kiev"}, {"Минск", "Europe/Minsk"}, {"Алма-Ата", "Asia/Almaty"},
	{"Ташкент", "Asia/Tashkent"}, {"Тбилиси", "Asia/Tbilisi"}, {"UTC", "UTC"},
}

// То же для тех, кто читает не по-русски: пояса других стран, подписи английские.
var worldTimezones = []tzOption{
	{"Los Angeles", "America/Los_Angeles"}, {"Denver", "America/Denver"}, {"Chicago", "America/Chicago"},
	{"New York", "America/New_York"}, {"São Paulo", "America/Sao_Paulo"}, {"UTC", "UTC"},
	{"London", "Europe/London"}, {"Berlin", "Europe/Berlin"}, {"Kyiv", "Europe/Kiev"},
	{"Moscow", "Europe/Moscow"}, {"Tbilisi", "Asia/Tbilisi"}, {"Dubai", "Asia/Dubai"},
	{"India", "Asia/Kolkata"}, {"Jakarta", "Asia/Jakarta"}, {"Singapore", "Asia/Singapore"},
	{"Manila", "Asia/Manila"}, {"Tokyo", "Asia/Tokyo"}, {"Sydney", "Australia/Sydney"},
}

func timezonesFor(lang string) []tzOption {
	if lang == i18n.Default {
		return commonTimezones
	}
	return worldTimezones
}

func timezoneView(lang string) View {
	v := View{Text: i18n.T(lang, "hub.tz_title")}
	zones := timezonesFor(lang)
	for i := 0; i < len(zones); i += 3 {
		var r []Button
		for _, tz := range zones[i:min(i+3, len(zones))] {
			r = append(r, btn(tz.Label, actTZ, tz.Name))
		}
		v.Rows = append(v.Rows, r)
	}
	v.Rows = append(v.Rows, row(btn(i18n.T(lang, "hub.btn_tz_other"), actTZ, "other")), backTo(lang, actSettings))
	return v
}

var digestTimes = []string{"06:00", "07:00", "08:00", "09:00", "10:00", "12:00", "18:00", "21:00"}

func digestView(lang string) View {
	v := View{Text: i18n.T(lang, "hub.digest_title")}
	for i := 0; i < len(digestTimes); i += 4 {
		var r []Button
		for _, t := range digestTimes[i:min(i+4, len(digestTimes))] {
			r = append(r, btn(t, actDigest, t))
		}
		v.Rows = append(v.Rows, r)
	}
	v.Rows = append(v.Rows, backTo(lang, actSettings))
	return v
}

// quietPresets: аргумент `ЧЧММ-ЧЧММ`, чтобы укладываться в callback_data без лишних двоеточий.
var quietPresets = []string{"2200-0800", "2300-0700", "0000-0900"}

func quietLabel(preset string) string {
	return preset[:2] + ":" + preset[2:4] + "–" + preset[5:7] + ":" + preset[7:9]
}

func quietView(lang string) View {
	v := View{Text: i18n.T(lang, "hub.quiet_title")}
	var r []Button
	for _, p := range quietPresets {
		r = append(r, btn(quietLabel(p), actQuiet, p))
	}
	v.Rows = append(v.Rows, r, row(btn(i18n.T(lang, "hub.btn_quiet_off"), actQuiet, "off")), backTo(lang, actSettings))
	return v
}

func languageView(lang string) View {
	v := View{Text: i18n.T(lang, "hub.lang_title")}
	var r []Button
	for _, code := range []string{"ru", "en"} {
		if i18n.Supported(code) {
			r = append(r, btn(map[string]string{"ru": "Русский", "en": "English"}[code], actLang, code))
		}
	}
	v.Rows = append(v.Rows, r, backTo(lang, actSettings))
	return v
}

func helpView(lang string, support bool) View {
	text := i18n.T(lang, "hub.help")
	if support {
		text += "\n" + i18n.T(lang, "hub.help_support")
	}
	return View{Text: text, Rows: [][]Button{toMenu(lang)}}
}

// simpleView — короткое сообщение с кнопкой возврата.
func simpleView(text string, back []Button) View { return View{Text: text, Rows: [][]Button{back}} }
