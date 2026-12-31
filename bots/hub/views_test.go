package main

import (
	"strings"
	"testing"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

func freeEnt() *apiclient.Entitlements {
	return &apiclient.Entitlements{
		Plan: apiclient.PlanState{Code: "free", Name: "Free"},
		Features: []apiclient.FeatureState{
			{Key: "diary.max_entries", Description: p("Максимум записей в дневнике"), Kind: "limit", Enabled: true, Limit: p(int64(300)), Used: p(int64(12))},
			{Key: "diary.import", Kind: "flag", Enabled: false},
		},
	}
}

func proEnt(auto bool) *apiclient.Entitlements {
	ends := time.Date(2026, 1, 31, 21, 30, 0, 0, time.UTC) // в Москве уже 1 февраля
	return &apiclient.Entitlements{
		Plan: apiclient.PlanState{Code: "pro", Name: "Pro", EndsAt: &ends, AutoRenew: &auto, Source: p("payment")},
		Features: []apiclient.FeatureState{
			{Key: "diary.max_entries", Description: p("Максимум записей в дневнике"), Kind: "limit", Enabled: true, Limit: nil, Used: p(int64(40))},
		},
	}
}

func proPlans() []apiclient.PlanInfo {
	return []apiclient.PlanInfo{
		{Code: "free", Name: "Free", PriceStars: 0},
		{Code: "pro", Name: "Pro", PriceStars: 299, PeriodDays: p(int32(30)), Features: []apiclient.PlanFeature{
			{Key: "diary.max_entries", Description: p("Максимум записей в дневнике"), Kind: "limit", Enabled: true},
			{Key: "diary.import", Kind: "flag", Enabled: true},
		}},
	}
}

func dataOf(v View) []string {
	var out []string
	for _, r := range v.Rows {
		for _, b := range r {
			if b.Data != "" {
				out = append(out, b.Data)
			}
		}
	}
	return out
}

func contains(list []string, s string) bool {
	for _, x := range list {
		if x == s {
			return true
		}
	}
	return false
}

func TestMenuHasTheSixSectionsAndMentionsWhereTheUserCameFrom(t *testing.T) {
	v := menuView("ru", "")
	for _, d := range []string{"bots", "plan", "pro", "friends", "set", "help"} {
		if !contains(dataOf(v), d) {
			t.Errorf("в меню нет кнопки %q: %v", d, dataOf(v))
		}
	}
	if from := menuView("ru", "diary"); !strings.Contains(from.Text, "«diary»") {
		t.Errorf("откуда пришёл человек не показано: %q", from.Text)
	}
}

func TestPlanViewForFreeAndPaidUsers(t *testing.T) {
	free := planView("ru", freeEnt(), "Europe/Moscow")
	for _, want := range []string{"Free", "Оформите Pro", "Максимум записей в дневнике: 12 из 300", "импорт списка: недоступно"} {
		if !strings.Contains(free.Text, want) {
			t.Errorf("free: нет %q\n%s", want, free.Text)
		}
	}
	if !contains(dataOf(free), "pro") || contains(dataOf(free), "cancel") {
		t.Errorf("кнопки free: %v", dataOf(free))
	}

	// дата показывается в часовом поясе пользователя
	renewing := planView("ru", proEnt(true), "Europe/Moscow")
	if !strings.Contains(renewing.Text, "Действует до 01.02.2026") || !strings.Contains(renewing.Text, "Автопродление включено") {
		t.Errorf("pro: %s", renewing.Text)
	}
	if !strings.Contains(renewing.Text, "без ограничений") || !contains(dataOf(renewing), "cancel") {
		t.Errorf("pro: лимит или кнопка отмены: %s %v", renewing.Text, dataOf(renewing))
	}
	utc := planView("ru", proEnt(true), "UTC")
	if !strings.Contains(utc.Text, "Действует до 31.01.2026") {
		t.Errorf("дата в UTC: %s", utc.Text)
	}

	canceled := planView("ru", proEnt(false), "Europe/Moscow")
	if !strings.Contains(canceled.Text, "Автопродление отключено") || !contains(dataOf(canceled), "resume") || contains(dataOf(canceled), "cancel") {
		t.Errorf("pro без автопродления: %s %v", canceled.Text, dataOf(canceled))
	}
}

func TestProShowcaseListsPlansAndHidesBuyWhenAlreadySubscribed(t *testing.T) {
	v := proView("ru", proPlans(), freeEnt())
	for _, want := range []string{"Pro: 299 ⭐ за 30 дн.", "Максимум записей в дневнике: без ограничений", "Подписка продлевается автоматически"} {
		if !strings.Contains(v.Text, want) {
			t.Errorf("витрина: нет %q\n%s", want, v.Text)
		}
	}
	if !contains(dataOf(v), "buy:pro") {
		t.Errorf("нет кнопки оформления: %v", dataOf(v))
	}
	if strings.Contains(v.Text, "Free:") {
		t.Errorf("бесплатный тариф не продаётся: %s", v.Text)
	}

	already := proView("ru", proPlans(), proEnt(true))
	if contains(dataOf(already), "buy:pro") || !strings.Contains(already.Text, "уже оформлено") {
		t.Errorf("повторная покупка не должна предлагаться: %s %v", already.Text, dataOf(already))
	}
	// подписка отменена, но ещё действует: можно оформить заново
	if !contains(dataOf(proView("ru", proPlans(), proEnt(false))), "buy:pro") {
		t.Error("при отменённом автопродлении оформление доступно")
	}
	if none := proView("ru", []apiclient.PlanInfo{{Code: "free", Name: "Free"}}, nil); !strings.Contains(none.Text, "пока недоступны") {
		t.Errorf("пустая витрина: %s", none.Text)
	}
}

func TestInvoiceViewHasAPayButtonWithTheLink(t *testing.T) {
	inv := &apiclient.Invoice{PlanName: "Pro", Amount: 299, PeriodDays: p(int32(30))}
	v := invoiceView("ru", inv, "https://t.me/$abc")
	if !strings.Contains(v.Text, "Pro") || !strings.Contains(v.Text, "299 ⭐ за 30 дн.") {
		t.Errorf("текст: %s", v.Text)
	}
	if v.Rows[0][0].URL != "https://t.me/$abc" || !strings.Contains(v.Rows[0][0].Text, "299") {
		t.Errorf("кнопка оплаты: %+v", v.Rows[0][0])
	}
}

func TestFriendsViewWithAndWithoutLinkAndReward(t *testing.T) {
	ref := &apiclient.ReferralInfo{Code: "abcdef0123", StartParam: "ref_abcdef0123", InvitedTotal: 3, InvitedPaid: 1}
	v := friendsView("ru", ref, "https://t.me/anime_hub_bot")
	if !strings.Contains(v.Text, "https://t.me/anime_hub_bot?start=ref_abcdef0123") || !strings.Contains(v.Text, "Приглашено: 3, оплатили: 1") {
		t.Errorf("со ссылкой: %s", v.Text)
	}
	if strings.Contains(v.Text, "За первую оплату") {
		t.Error("награда выключена: не обещаем её")
	}
	ref.Reward = apiclient.RewardInfo{Enabled: true, Days: 7, Plan: "pro"}
	if r := friendsView("ru", ref, ""); !strings.Contains(r.Text, "7 дн. тарифа pro") || !strings.Contains(r.Text, "abcdef0123") || strings.Contains(r.Text, "https://") {
		t.Errorf("без ссылки, с наградой: %s", r.Text)
	}
}

func TestSettingsButtonsCarryAbsoluteTargetValues(t *testing.T) {
	prof := &apiclient.Profile{Dubs: apiclient.DubsAuto, Timezone: "Europe/Berlin", Settings: apiclient.Settings{DigestTime: "08:30", NotificationsEnabled: true, QuietFrom: p("22:00"), QuietTo: p("08:00")}}
	v := settingsView("ru", prof, false)
	for _, want := range []string{"Europe/Berlin", "08:30", "22:00–08:00", "Уведомления: включены"} {
		if !strings.Contains(v.Text, want) {
			t.Errorf("нет %q: %s", want, v.Text)
		}
	}
	// нажатие «выключить» несёт целевое значение 0, а не «переключить»: повтор безопасен
	if !contains(dataOf(v), "nt:0") || contains(dataOf(v), "nt:1") {
		t.Errorf("кнопки: %v", dataOf(v))
	}
	if contains(dataOf(v), "lang") {
		t.Error("пока один язык: кнопки языка нет")
	}
	prof.Settings.NotificationsEnabled, prof.Settings.QuietFrom, prof.Settings.QuietTo = false, nil, nil
	off := settingsView("ru", prof, true)
	if !contains(dataOf(off), "nt:1") || !contains(dataOf(off), "lang") || !strings.Contains(off.Text, "Тихие часы: выключены") {
		t.Errorf("выключенные настройки: %s %v", off.Text, dataOf(off))
	}
}

func TestPickersOfferCommonChoices(t *testing.T) {
	tz := timezoneView("ru")
	for _, want := range []string{"tz:Europe/Moscow", "tz:Asia/Vladivostok", "tz:UTC", "tz:other"} {
		if !contains(dataOf(tz), want) {
			t.Errorf("tz: нет %q", want)
		}
	}
	if d := digestView("ru"); !contains(dataOf(d), "dt:08:00") {
		t.Errorf("digest: %v", dataOf(d))
	}
	q := quietView("ru")
	for _, want := range []string{"qh:2200-0800", "qh:off"} {
		if !contains(dataOf(q), want) {
			t.Errorf("quiet: нет %q", want)
		}
	}
	if quietLabel("2200-0800") != "22:00–08:00" {
		t.Errorf("метка: %q", quietLabel("2200-0800"))
	}
}

func TestBotsViewListsLinks(t *testing.T) {
	bots := []apiclient.BotInfo{
		{Code: "diary", Name: "Дневник", Description: p("Учёт просмотренного"), Url: p("https://t.me/diary_bot")},
		{Code: "subs", Name: "Подписки"}, // ещё без ссылки
	}
	v := botsView("ru", bots)
	if !strings.Contains(v.Text, "• Дневник — Учёт просмотренного") || !strings.Contains(v.Text, "• Подписки") {
		t.Errorf("текст: %s", v.Text)
	}
	var urls int
	for _, r := range v.Rows {
		for _, b := range r {
			if b.URL != "" {
				urls++
			}
		}
	}
	if urls != 1 {
		t.Errorf("кнопок-ссылок: %d, ожидалась одна (у бота без ссылки её нет)", urls)
	}
	if e := botsView("ru", nil); !strings.Contains(e.Text, "Пока нет") {
		t.Errorf("пусто: %s", e.Text)
	}
}

// Каждая кнопка каждого экрана: callback_data не длиннее 64 байт и разбирается маршрутизатором; тексты берутся из каталога
// (ключ вместо текста означает пропуск в переводе).
func TestEveryScreenIsRenderableAndWithinTelegramLimits(t *testing.T) {
	prof := &apiclient.Profile{Dubs: apiclient.DubsAuto, Timezone: "Europe/Moscow", Settings: apiclient.Settings{DigestTime: "09:00", NotificationsEnabled: true}}
	views := map[string]View{
		"menu": menuView("ru", "diary"), "bots": botsView("ru", []apiclient.BotInfo{{Name: "x", Url: p("https://t.me/x_bot")}}),
		"plan free": planView("ru", freeEnt(), "UTC"), "plan pro": planView("ru", proEnt(true), "UTC"), "plan canceled": planView("ru", proEnt(false), "UTC"),
		"pro": proView("ru", proPlans(), freeEnt()), "invoice": invoiceView("ru", &apiclient.Invoice{PlanName: "Pro", Amount: 1}, "https://t.me/$x"),
		"cancel": cancelConfirmView("ru", "01.01.2026"), "friends": friendsView("ru", &apiclient.ReferralInfo{StartParam: "ref_x", Reward: apiclient.RewardInfo{Enabled: true}}, "https://t.me/h"),
		"settings": settingsView("ru", prof, true), "tz": timezoneView("ru"), "digest": digestView("ru"), "quiet": quietView("ru"),
		"lang": languageView("ru"), "help": helpView("ru", true),
	}
	for name, v := range views {
		if strings.TrimSpace(v.Text) == "" || len([]rune(v.Text)) > 4096 {
			t.Errorf("%s: текст пуст или длиннее 4096 символов", name)
		}
		if strings.Contains(v.Text, "hub.") || strings.Contains(v.Text, "mw.") {
			t.Errorf("%s: в тексте остался ключ каталога: %q", name, v.Text)
		}
		for _, r := range v.Rows {
			for _, b := range r {
				if strings.HasPrefix(b.Text, "hub.") || b.Text == "" {
					t.Errorf("%s: кнопка без текста: %+v", name, b)
				}
				if b.Data != "" {
					if len(b.Data) > maxCallbackData {
						t.Errorf("%s: callback_data %q длиннее 64 байт", name, b.Data)
					}
					if _, ok := parseCallback(b.Data); !ok {
						t.Errorf("%s: маршрутизатор не разбирает %q", name, b.Data)
					}
				}
			}
		}
	}
	// длиннейшее название зоны из списка и самый длинный возможный тариф тоже помещаются
	for _, tz := range commonTimezones {
		if d := cbData(actTZ, tz.Name); len(d) > maxCallbackData || d == actMenu {
			t.Errorf("зона %s не помещается в callback_data", tz.Name)
		}
	}
	if d := cbData(actTZ, "America/Argentina/Buenos_Aires"); len(d) > maxCallbackData {
		t.Errorf("самое длинное название IANA не помещается: %d", len(d))
	}
}
