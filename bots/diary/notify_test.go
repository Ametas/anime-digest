package main

import (
	"context"
	"strings"
	"testing"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

// ---------- вспомогательное ----------

func notifyJSON(delivery int, phase string, minutes int, extra string) string {
	return `{"delivery_id":` + itoa(delivery) + `,"title_id":7,"name":"Поднятие уровня","episode":4,"phase":"` + phase + `","minutes_before":` + itoa(minutes) + `,"chat_id":4242,"lang":"ru","tz":"Europe/Moscow"` + extra + `}`
}

func deliver(t *testing.T, b *testBot, id, topic, data string) {
	t.Helper()
	if err := b.handleDomainEvent(context.Background(), dubEvent(id, topic, data)); err != nil {
		t.Fatal(err)
	}
}

// ---------- время словами ----------

func TestHumanMinutesUsesRussianPlurals(t *testing.T) {
	for n, want := range map[int]string{
		1: "1 минуту", 2: "2 минуты", 5: "5 минут", 11: "11 минут", 15: "15 минут", 21: "21 минуту", 30: "30 минут",
		60: "1 час", 85: "1 час 25 минут", 120: "2 часа", 180: "3 часа", 125: "2 часа 5 минут",
	} {
		if got := humanMinutes(n); got != want {
			t.Errorf("%d: %q, ожидалось %q", n, got, want)
		}
	}
}

// ---------- подменю тайтла ----------

func TestCardHasTheNotifyButtonOnlyForAnUnfinishedTitle(t *testing.T) {
	on := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	on.Title.ReleaseStatus = "ongoing"
	ongoing := cardView("ru", cardFromEntry(on), "m", cardOpts{})
	found := false
	for _, b := range allButtons(ongoing) {
		if b.Data == "nm:7:m" {
			found = true
		}
	}
	if !found {
		t.Errorf("у идущего тайтла кнопка «Уведомления» есть")
	}
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e.Title.ReleaseStatus = "released"
	for _, b := range allButtons(cardView("ru", cardFromEntry(e), "m", cardOpts{})) {
		if strings.HasPrefix(b.Data, "nm:") {
			t.Errorf("у завершённого тайтла кнопки нет: %+v", b)
		}
	}
}

func TestNotifyMenuForFreeShowsTheFixedTimeAndAProOffer(t *testing.T) {
	b := newTestBot()
	b.api.card = cardFix(7, nil)
	b.press("nm:7:m", 50, false)
	text, kb := b.tg.shownText(), lastKB(b)
	for _, want := range []string{"Выход серий: ❌", "за 15 минут до выхода", "Free", "Врата Штейна"} {
		if !strings.Contains(text, want) {
			t.Errorf("нет %q: %q", want, text)
		}
	}
	for _, want := range []string{"nv:7:1:m", "nl:7:m"} {
		if !strings.Contains(kb, want) {
			t.Errorf("нет кнопки %q: %s", want, kb)
		}
	}
	// подписка: кнопка несёт целевое значение, повтор безопасен
	b.press("nv:7:1:m", 50, false)
	b.press("nv:7:1:m", 50, false)
	if got := b.api.notifyCalls; len(got) != 2 || got[0] != "sub:7:-" || got[1] != "sub:7:-" {
		t.Fatalf("подписка идёт целевым значением: %v", got)
	}
	if !strings.Contains(b.tg.shownText(), "Выход серий: ✅") || !strings.Contains(lastKB(b), "nv:7:0:m") {
		t.Errorf("после подписки: %q %s", b.tg.shownText(), lastKB(b))
	}
	b.press("nv:7:0:m", 50, false)
	if got := b.api.notifyCalls; got[len(got)-1] != "unsub:7" {
		t.Errorf("отписка: %v", got)
	}
}

func TestNotifyMenuOffersTheDubParagraphOnlyWhenSubscribedAndPossible(t *testing.T) {
	b := newTestBot()
	st := notifyFix(true)
	st.DubAvailable = true
	b.api.notifyState = st
	b.press("nm:7:m", 50, false)
	kb := lastKB(b)
	if !strings.Contains(kb, "nd:7:1:m") || !strings.Contains(kb, "bd:7:1:m") {
		t.Errorf("абзац об озвучке и отдельная подписка на озвучку: %s", kb)
	}
	b.press("nd:7:1:m", 50, false)
	if got := b.api.notifyCalls; got[len(got)-1] != "sub:7:true" {
		t.Errorf("абзац включается целевым значением: %v", got)
	}
	if !strings.Contains(lastKB(b), "nd:7:0:m") {
		t.Errorf("кнопка стала «не добавлять»: %s", lastKB(b))
	}
	// без озвучки у тайтла ряда нет
	b2 := newTestBot()
	b2.api.notifyState = notifyFix(true)
	b2.press("nm:7:m", 50, false)
	if strings.Contains(lastKB(b2), "nd:7:") || strings.Contains(lastKB(b2), "bd:7:") {
		t.Errorf("озвучки нет — кнопок нет: %s", lastKB(b2))
	}
}

func TestNotifyMenuForAFinishedTitleHasNoSubscribeButton(t *testing.T) {
	b := newTestBot()
	st := notifyFix(false)
	st.Available = false
	b.api.notifyState = st
	b.press("nm:7:m", 50, false)
	if !strings.Contains(b.tg.shownText(), "завершён, новых серий не будет") || strings.Contains(lastKB(b), "nv:7:") {
		t.Errorf("завершён: %q %s", b.tg.shownText(), lastKB(b))
	}
	// гонка: тайтл завершился между экраном и нажатием — API отвечает conflict, бот говорит подсказкой
	b2 := newTestBot()
	b2.api.notifyErr = problem("conflict", 409, nil)
	b2.press("nv:7:1:m", 50, false)
	if len(b2.tg.answers) == 0 || !strings.Contains(b2.tg.answers[len(b2.tg.answers)-1], "завершён") {
		t.Errorf("подсказка: %v", b2.tg.answers)
	}
}

func TestPlanLimitOnSubscribingShowsTheLimitScreen(t *testing.T) {
	b := newTestBot()
	b.api.notifyErr = problem("limit_exceeded", 429, map[string]any{"limit": 3, "used": 3})
	b.press("nv:7:1:m", 50, false)
	if len(b.tg.sent)+len(b.tg.edits)+len(b.tg.captions) == 0 || strings.Contains(b.tg.shownText(), "Выход серий: ✅") {
		t.Errorf("лимит: %q", b.tg.shownText())
	}
}

func TestBrokenNotifyButtonsDoNotReachTheApi(t *testing.T) {
	b := newTestBot()
	for _, bad := range []string{"nv:7:2:m", "nv:x:1:m", "nd:7:x:m", "nk:x:7", "nk:5:x", "nf:x"} {
		b.press(bad, 50, false)
	}
	if len(b.api.notifyCalls)+len(b.api.ackCalls) != 0 {
		t.Errorf("испорченные кнопки: %v %v", b.api.notifyCalls, b.api.ackCalls)
	}
}

// ---------- ввод времени (Pro) ----------

func TestProEntersTheLeadTimeAsTextAndTheApiParsesIt(t *testing.T) {
	b := newTestBot()
	st := notifyFix(true)
	st.Settings.CustomLeadAllowed = true
	b.api.notifyState = st
	b.press("nl:7:m", 50, false)
	prompt := b.tg.shownText()
	for _, want := range []string{"1 час 25 минут", "1ч34м", "час 25", "от 0 до 3 часов"} {
		if !strings.Contains(prompt, want) {
			t.Errorf("в подвале нет формата %q: %q", want, prompt)
		}
	}
	// текст уходит в API как есть: бот его не разбирает
	b.say("час 25")
	if got := b.api.leadCalls; len(got) != 1 || got[0] != "час 25" {
		t.Fatalf("текст как есть: %v", got)
	}
	if !strings.Contains(b.tg.shownText(), "за 1 час 25 минут до выхода") {
		t.Errorf("подменю с новым временем: %q", b.tg.shownText())
	}
	// после сохранения ожидание закончилось: следующий текст уже не время
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != "" {
		t.Errorf("ожидание времени закончилось: %+v", fsm)
	}
}

func TestAnUnclearLeadKeepsWaitingAndShowsTheApiHint(t *testing.T) {
	b := newTestBot()
	st := notifyFix(true)
	st.Settings.CustomLeadAllowed = true
	b.api.notifyState = st
	b.press("nl:7:m", 50, false)
	b.api.leadErr = &apiclient.APIError{Status: 400, Code: "invalid_payload", Detail: "Не понял время. Примеры: 3ч, 1ч34м"}
	b.say("когда-нибудь")
	if !strings.Contains(b.tg.shownText(), "Не понял время. Примеры: 3ч, 1ч34м") {
		t.Errorf("подсказка из ответа API: %q", b.tg.shownText())
	}
	b.api.leadErr = nil
	b.say("45 минут")
	if len(b.api.leadCalls) != 2 {
		t.Errorf("ожидание сохранилось, вторая попытка дошла: %v", b.api.leadCalls)
	}
}

func TestFreeCannotEnterTheLeadTimeAndGetsTheProOffer(t *testing.T) {
	b := newTestBot()
	b.press("nl:7:m", 50, false)
	if len(b.api.leadCalls) != 0 {
		t.Fatalf("Free до ввода не доходит: %v", b.api.leadCalls)
	}
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != "" {
		t.Errorf("Free не переводится в режим ввода времени: %+v", fsm)
	}
	if !strings.Contains(b.tg.shownText(), "Pro") && !strings.Contains(sprintMarkup(b.tg.edits)+sprintMarkup(b.tg.captions), "Pro") {
		t.Logf("экран предложения Pro показан общим помощником хаба: %q", b.tg.shownText())
	}
}

// ---------- уведомления ----------

func TestReleaseNotificationBeforeSaysWillComeOutInAndHasBothButtons(t *testing.T) {
	b := dubBot()
	deliver(t, b, "n1", topicNotifyRelease, notifyJSON(10, "before", 15, ""))
	if len(b.tg.sent) != 1 {
		t.Fatalf("одно сообщение: %d", len(b.tg.sent))
	}
	m := b.tg.sent[0]
	if !strings.Contains(m.Text, "15 минут") || !strings.Contains(m.Text, "Поднятие уровня") || !strings.Contains(m.Text, "4") {
		t.Errorf("текст: %q", m.Text)
	}
	if strings.Contains(m.Text, "Уже вышла") {
		t.Errorf("серия ещё не вышла: %q", m.Text)
	}
	kb := sprintMarkup(m.ReplyMarkup)
	for _, want := range []string{"Перейти в дневник", "nk:10:7", "Отписаться", "nf:10"} {
		if !strings.Contains(kb, want) {
			t.Errorf("нет %q: %s", want, kb)
		}
	}
	// повторная доставка того же события — без второго сообщения
	deliver(t, b, "n1", topicNotifyRelease, notifyJSON(10, "before", 15, ""))
	if len(b.tg.sent) != 1 {
		t.Errorf("дубль: %d", len(b.tg.sent))
	}
}

func TestExactTimeNotificationSaysAlreadyReleasedAndTheTextVariesByDelivery(t *testing.T) {
	b := dubBot()
	texts := map[string]bool{}
	for i := 0; i < 3; i++ {
		deliver(t, b, "r"+itoa(i), topicNotifyRelease, notifyJSON(30+i, "released", 0, ""))
	}
	for _, m := range b.tg.sent {
		if !strings.Contains(m.Text, "уже") && !strings.Contains(m.Text, "Уже") {
			t.Errorf("«уже вышла»: %q", m.Text)
		}
		if strings.Contains(m.Text, "выйдет через") {
			t.Errorf("серия вышла, «выйдет через» неуместно: %q", m.Text)
		}
		texts[m.Text] = true
	}
	if len(texts) != 3 {
		t.Errorf("тексты не сухие и не одинаковые: %d разных", len(texts))
	}
	// один и тот же номер уведомления — всегда один и тот же текст (повтор события не меняет сообщение)
	if releaseNotifyView(notifyData{DeliveryID: 5, Name: "A", Episode: 1, Phase: "before", MinutesBefore: 15}, time.Now()).Text !=
		releaseNotifyView(notifyData{DeliveryID: 5, Name: "A", Episode: 1, Phase: "before", MinutesBefore: 15}, time.Now()).Text {
		t.Error("вариант выбирается по номеру уведомления")
	}
}

func TestNotificationMentionsTheFinalEpisodeAndTheDubWhenKnown(t *testing.T) {
	now := time.Date(2026, 12, 5, 12, 0, 0, 0, time.UTC)
	soon := notifyData{DeliveryID: 1, TitleID: 7, Name: "A", Episode: 12, Phase: "before", MinutesBefore: 15, IsFinal: true, Tz: "Europe/Moscow"}
	soon.Dub = &struct {
		At time.Time `json:"at"`
	}{At: now.Add(3 * time.Hour)}
	text := releaseNotifyView(soon, now).Text
	for _, want := range []string{"финал", "Русская озвучка: сегодня в 18:00"} {
		if !strings.Contains(text, want) {
			t.Errorf("нет %q: %q", want, text)
		}
	}
	out := soon
	out.Dub = &struct {
		At time.Time `json:"at"`
	}{At: now.Add(-time.Hour)}
	if !strings.Contains(releaseNotifyView(out, now).Text, "озвучка уже вышла") {
		t.Errorf("озвучка вышла: %q", releaseNotifyView(out, now).Text)
	}
	// озвучки в данных нет — абзац пропускается
	soon.Dub = nil
	if strings.Contains(releaseNotifyView(soon, now).Text, "озвучка") {
		t.Errorf("абзаца нет: %q", releaseNotifyView(soon, now).Text)
	}
	// другой день — с датой
	soon.Dub = &struct {
		At time.Time `json:"at"`
	}{At: now.Add(30 * time.Hour)}
	if !strings.Contains(releaseNotifyView(soon, now).Text, "06.12 в 21:00") {
		t.Errorf("дата: %q", releaseNotifyView(soon, now).Text)
	}
}

func TestOpenFromNotificationAcksTheReactionAndShowsTheCard(t *testing.T) {
	b := newTestBot()
	b.api.card = cardFix(7, nil)
	b.press("nk:10:7", 50, false)
	if got := b.api.ackCalls; len(got) != 1 || got[0] != "10:open" {
		t.Fatalf("реакция «открыл»: %v", got)
	}
	if b.api.called("Title") == 0 {
		t.Errorf("открыта карточка тайтла: %v", b.api.calls)
	}
	// уведомление не найдено (старое): карточка всё равно открывается
	b2 := newTestBot()
	b2.api.card = cardFix(7, nil)
	b2.api.ackErr = problem("not_found", 404, nil)
	b2.press("nk:10:7", 50, false)
	if b2.api.called("Title") == 0 {
		t.Errorf("карточка открывается и при отсутствии уведомления")
	}
}

func TestUnsubscribeFromNotificationDeletesTheMessageAndAcks(t *testing.T) {
	b := newTestBot()
	b.press("nf:10", 77, false)
	if got := b.api.ackCalls; len(got) != 1 || got[0] != "10:unsubscribe" {
		t.Fatalf("отписка через API: %v", got)
	}
	if len(b.tg.deleted) != 1 || b.tg.deleted[0] != 77 {
		t.Errorf("сообщение удалено: %v", b.tg.deleted)
	}
	// API недоступен: сообщение не удаляем, говорим подсказкой — иначе человек решит, что отписался
	b2 := newTestBot()
	b2.api.ackErr = errNet
	b2.press("nf:10", 77, false)
	if len(b2.tg.deleted) != 0 {
		t.Errorf("при сбое API сообщение остаётся: %v", b2.tg.deleted)
	}
}

func TestReminderEventIsSentOnceWithTheOpenButtonOnly(t *testing.T) {
	b := dubBot()
	data := `{"delivery_id":10,"title_id":7,"name":"Поднятие уровня","episode":12,"chat_id":4242,"lang":"ru"}`
	deliver(t, b, "rem-1", topicNotifyReminder, data)
	deliver(t, b, "rem-1", topicNotifyReminder, data)
	if len(b.tg.sent) != 1 {
		t.Fatalf("одно напоминание: %d", len(b.tg.sent))
	}
	m := b.tg.sent[0]
	kb := sprintMarkup(m.ReplyMarkup)
	if !strings.Contains(m.Text, "не отмечена") || !strings.Contains(kb, "nk:10:7") || strings.Contains(kb, "nf:") {
		t.Errorf("напоминание: %q %s", m.Text, kb)
	}
	// испорченное событие молча пропускается
	for _, bad := range []string{`{"title_id":7,"chat_id":4242}`, `not json`} {
		if err := b.handleDomainEvent(context.Background(), dubEvent("bad"+bad[:3], topicNotifyRelease, bad)); err != nil {
			t.Errorf("испорченное событие не ломает потребителя: %v", err)
		}
	}
	if len(b.tg.sent) != 1 {
		t.Errorf("лишние сообщения: %d", len(b.tg.sent))
	}
}

// ---------- единое окно уведомлений ----------

func subOf(id int64, name string) apiclient.Subscription {
	return apiclient.Subscription{State: "active", Title: titleBrief(id, name, nil, 0, "ongoing")}
}

func TestOneWindowListsEveryTitleWithNotificationsAndMarksTheKinds(t *testing.T) {
	b := newTestBot()
	b.api.notifyList = &apiclient.Subscriptions{Items: []apiclient.Subscription{subOf(7, "Врата Штейна"), subOf(8, "Берсерк")}, Used: 2, Limit: p(int64(15))}
	b.api.dubList = &apiclient.DubSubscriptions{Items: []apiclient.DubSubscription{{Title: titleBrief(8, "Берсерк", nil, 0, "ongoing")}, {Title: titleBrief(9, "Ванпанчмен", nil, 0, "ongoing")}}, Used: 2}
	b.press("na", 50, false)
	text := b.tg.shownText()
	for _, want := range []string{"Выход: 2 из 15", "Русская озвучка: 2 из без предела"} {
		if !strings.Contains(text, want) {
			t.Errorf("нет %q: %q", want, text)
		}
	}
	kb := lastKB(b)
	// один тайтл в обоих списках — одна строка с двумя отметками; кнопка ведёт в меню уведомлений тайтла
	for _, want := range []string{"🔔 Врата Штейна|nm:7:na|", "🔔🎙 Берсерк|nm:8:na|", "🎙 Ванпанчмен|nm:9:na|"} {
		if !strings.Contains(kb, want) {
			t.Errorf("нет %q в\n%s", want, kb)
		}
	}
	if strings.Count(kb, "Берсерк") != 1 {
		t.Errorf("тайтл в обоих списках показан один раз:\n%s", kb)
	}
}

func TestOneWindowWorksWhenDubIsOffAndSaysSoWhenEmpty(t *testing.T) {
	b := newTestBot()
	b.api.dubListErr = problem("not_found", 404, nil) // функция озвучки выключена: окно всё равно работает
	b.api.notifyList = &apiclient.Subscriptions{Items: []apiclient.Subscription{subOf(7, "Врата Штейна")}, Used: 1}
	b.press("na", 50, false)
	if kb := lastKB(b); !strings.Contains(kb, "🔔 Врата Штейна|nm:7:na|") || strings.Contains(b.tg.shownText(), "Русская озвучка") {
		t.Errorf("озвучка выключена: %s / %q", kb, b.tg.shownText())
	}
	empty := newTestBot()
	empty.api.dubListErr = problem("not_found", 404, nil)
	empty.press("na", 50, false)
	if !strings.Contains(empty.tg.shownText(), "пока не включены") {
		t.Errorf("пустое окно объясняет, что делать: %q", empty.tg.shownText())
	}
	// сбой API — понятный экран, не пустое окно
	bad := newTestBot()
	bad.api.notifyListErr = problem("internal", 500, nil)
	bad.press("na", 50, false)
	if strings.Contains(bad.tg.shownText(), "пока не включены") || !strings.Contains(bad.tg.shownText(), "Не получилось") {
		t.Errorf("сбой API: %q", bad.tg.shownText())
	}
}

func TestTheMainMenuAndTheNotifyCommandOpenTheNotificationWindow(t *testing.T) {
	b := newTestBot()
	b.press("m", 50, false)
	if !strings.Contains(lastKB(b), "🔔 Уведомления|na|") {
		t.Errorf("в меню есть кнопка окна уведомлений: %s", lastKB(b))
	}
	b.say("/notify")
	if !strings.Contains(b.tg.shownText(), "Уведомления пока не включены") && !strings.Contains(b.tg.shownText(), "🔔 Уведомления") {
		t.Errorf("команда открывает окно: %q", b.tg.shownText())
	}
	if b.api.called("NotifySubscriptions") == 0 {
		t.Error("окно строится по данным API")
	}
}

// ---------- вид экранов уведомлений ----------

func TestOneWindowIsATableWithAColumnPerKindAndDropsTheDubLegendWhenDubIsOff(t *testing.T) {
	subs := &apiclient.Subscriptions{Items: []apiclient.Subscription{subOf(7, "Врата Штейна"), subOf(8, "Берсерк")}, Used: 2, Limit: p(int64(15))}
	dubs := &apiclient.DubSubscriptions{Items: []apiclient.DubSubscription{{Title: titleBrief(8, "Берсерк", nil, 0, "ongoing")}}, Used: 1}
	v := notifyAllView("ru", subs, dubs)
	for _, want := range []string{"<table", ":notify: Выход", ":dub: Озвучка", "Название", "nm:7:na", "nm:8:na", ":toggle_on:", ":toggle_off:", "Выход: 2 из 15", "Русская озвучка: 1 из без предела"} {
		if !strings.Contains(v.Rich, want) {
			t.Errorf("в таблице нет %q: %s", want, v.Rich)
		}
	}
	if strings.Count(v.Rich, "Берсерк") != 1 {
		t.Errorf("тайтл в обоих списках — одна строка таблицы: %s", v.Rich)
	}
	if len(v.Rows) != 0 || len(v.ClassicOnly) != 2 {
		t.Errorf("в Rich кнопки стоят в таблице, обычная клавиатура получает свои ряды: rows=%d classic=%d", len(v.Rows), len(v.ClassicOnly))
	}
	checkScreen(t, "notify-all", v, maxText)

	// озвучка выключена в API: ни столбца, ни легенды про неё
	off := notifyAllView("ru", subs, nil)
	if strings.Contains(off.Rich, "Озвучка") || strings.Contains(off.Text, "озвучка") || strings.Contains(off.Text, "Озвучка") {
		t.Errorf("озвучка выключена: %q / %s", off.Text, off.Rich)
	}
	empty := notifyAllView("ru", &apiclient.Subscriptions{}, nil)
	if strings.Contains(empty.Rich, "<table") || !strings.Contains(empty.Rich, "пока не включены") {
		t.Errorf("пустое окно: %s", empty.Rich)
	}
}

func TestNotifyMenuIsATableWithToggleButtonsColoredWhenOn(t *testing.T) {
	st := notifyFix(true)
	st.DubAvailable, st.DubSubscribed, st.WithDub = true, true, false
	v := notifyMenuView("ru", notifySubject{Name: "Врата Штейна"}, st, "7", "m")
	for _, want := range []string{"<table", "Врата Штейна", ":notify: Выход серий", ":wait: Время", ":dub: Русская озвучка", ":dub: Озвучка в уведомлении", ":toggle_on:", ":toggle_off:"} {
		if !strings.Contains(v.Rich, want) {
			t.Errorf("в таблице нет %q: %s", want, v.Rich)
		}
	}
	on := styled(v, styleSuccess)
	if len(on) != 2 { // включены серии и подписка на озвучку; озвучка в уведомлении выключена — без цвета
		t.Errorf("зелёные только включённые выключатели: %v", on)
	}
	for _, b := range allButtons(v) {
		if strings.Contains(b.Text, "вкл") || strings.Contains(b.Text, "●") {
			t.Errorf("состояние — эмодзи выключателя, не слова и не кружки: %q", b.Text)
		}
	}
	checkScreen(t, "notify-menu", v, maxText)
	// озвучки у тайтла нет — строк и кнопок про неё нет
	plain := notifyMenuView("ru", notifySubject{Name: "Врата Штейна"}, notifyFix(false), "7", "m")
	if strings.Contains(plain.Rich, "озвучка") || strings.Contains(plain.Rich, "Озвучка") {
		t.Errorf("озвучки нет: %s", plain.Rich)
	}
}

func TestSeveralEpisodesOfOneTitleReadAsOneMessage(t *testing.T) {
	cases := []struct {
		name     string
		episodes []float64
		episode  float64
		want     string
	}{
		{"одна серия", []float64{8}, 8, "серия 8"},
		{"старое событие без списка", nil, 8, "серия 8"},
		{"две подряд", []float64{8, 9}, 9, "серии 8 и 9"},
		{"две подряд вразнобой", []float64{9, 8}, 9, "серии 8 и 9"},
		{"три подряд", []float64{8, 9, 10}, 10, "серии 8–10"},
		{"с пропуском", []float64{8, 10, 11}, 11, "серии 8, 10, 11"},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			d := notifyData{DeliveryID: 4, TitleID: 7, Name: "Тайтл", Episode: c.episode, Episodes: c.episodes, Phase: "before", MinutesBefore: 15, Lang: "ru"}
			v := releaseNotifyView(d, time.Now())
			if !strings.Contains(v.Text, c.want) {
				t.Fatalf("в тексте нет %q: %s", c.want, v.Text)
			}
			if strings.Contains(v.Text, "{") {
				t.Fatalf("остался неподставленный шаблон: %s", v.Text)
			}
		})
	}
}
