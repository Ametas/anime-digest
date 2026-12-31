package main

import (
	"context"
	"regexp"
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// teamKeys — тексты, которые видят только команда поддержки и администраторы: они русские.
var teamKeys = []string{
	"hub.support_card", "hub.support_pay", "hub.btn_support_close", "hub.btn_support_spam", "hub.btn_support_unspam", "hub.support_closed",
	"hub.support_spammed", "hub.support_unspammed", "hub.support_undelivered", "hub.support_retry",
	"hub.refund_usage", "hub.refund_done", "hub.refund_already", "hub.refund_not_found", "hub.refund_tg_failed", "hub.refund_api_fail",
	// слово «Язык» стоит рядом с Language нарочно: его ищет тот, кто не читает по-английски
	"hub.btn_lang",
	// названия ботов по-русски приходят из реестра
	"hub.bot_hub_name", "hub.bot_hub_desc", "hub.bot_diary_name", "hub.bot_diary_desc",
}

var cyrillic = regexp.MustCompile(`\p{Cyrillic}`)

func TestEnglishTextsAreComplete(t *testing.T) {
	if gaps := i18n.Gaps("en", teamKeys...); len(gaps) != 0 {
		t.Errorf("английские тексты: %v", gaps)
	}
}

// Из API приходят русские названия ботов и описания функций тарифа: на английский экран они попасть не должны.
func TestEnglishScreensHideRussianWordsFromTheAPI(t *testing.T) {
	limit := int64(300)
	ent := &apiclient.Entitlements{
		Plan: apiclient.PlanState{Code: "free", Name: "Free"},
		Features: []apiclient.FeatureState{
			{Key: "diary.max_entries", Kind: "limit", Enabled: true, Limit: &limit, Description: p("Максимум записей в дневнике")},
			{Key: "diary.unknown", Kind: "flag", Enabled: true, Description: p("Новая функция")},
		},
	}
	plans := []apiclient.PlanInfo{{Code: "pro", Name: "Pro", PriceStars: 299, Features: []apiclient.PlanFeature{
		{Key: "diary.import", Kind: "flag", Enabled: true, Description: p("Импорт списка")},
	}}}
	bots := []apiclient.BotInfo{
		{Code: "diary", Name: "Дневник просмотра", Description: p("Бот отслеживания"), Url: p("https://t.me/diary_bot")},
		{Code: "newbot", Name: "Новый", Description: p("Описание")},
	}
	views := map[string]View{
		"plan": planView("en", ent, "UTC"), "pro": proView("en", plans, ent), "bots": botsView("en", bots),
		"tz": timezoneView("en"), "dubs": dubsView("en"), "help": helpView("en", true), "menu": menuView("en", ""),
	}
	for name, v := range views {
		text := v.Text
		for _, r := range v.Rows {
			for _, b := range r {
				text += "\n" + b.Text
			}
		}
		if cyrillic.MatchString(text) {
			t.Errorf("%s: %s", name, text)
		}
	}
	if !strings.Contains(views["plan"].Text, "diary entries: 0 of 300") || !strings.Contains(views["bots"].Text, "Watch diary") {
		t.Errorf("plan: %s\nbots: %s", views["plan"].Text, views["bots"].Text)
	}
}

func TestDubsChoiceIsSavedInTheProfile(t *testing.T) {
	h := newTestHub()
	h.dispatch(h.ctx(), cbUpdate("dub", 1))
	if h.api.called("PatchMe") != 0 {
		t.Fatal("список выбора ничего не сохраняет")
	}
	h.dispatch(h.ctx(), cbUpdate("dub:none", 1))
	if got := h.api.patched[len(h.api.patched)-1]; got.Dubs == nil || *got.Dubs != apiclient.DubsNone || got.Language != nil {
		t.Errorf("patch: %+v", got)
	}
}

// Платёж записался со второй попытки: сообщение приходит на языке человека, хотя апдейта от него уже нет.
func TestARetriedPaymentIsAnnouncedInThePersonsLanguage(t *testing.T) {
	h := newTestHub()
	_ = h.pending.Push(context.Background(), PendingPayment{UserID: testUser, ChatID: testUser, Lang: "en"})
	h.api.recorded = &apiclient.RecordedPayment{Subscription: &apiclient.SubscriptionInfo{}}
	h.retryPending(context.Background())
	if got := h.tg.lastText(); !strings.Contains(got, "Pro is active") {
		t.Errorf("текст: %q", got)
	}
}

func TestPreCheckoutSpeaksTheProfileLanguage(t *testing.T) {
	h := newTestHub()
	h.api.preDec = &apiclient.PreCheckoutDecision{Ok: false, Reason: p("payload_expired")}
	s := &botmw.Session{TelegramID: testUser, ChatID: testUser, Lang: "en"}
	h.dispatch(h.ctxFor(s), preCheckoutUpdate())
	if got := h.tg.preAnswer[0].ErrorMessage; !strings.HasPrefix(got, "This invoice has expired") {
		t.Errorf("текст: %q", got)
	}
}
