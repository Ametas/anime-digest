package main

import (
	"context"
	"errors"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

type memDedup struct {
	mu   sync.Mutex
	seen map[string]bool
}

func newMemDedup() *memDedup { return &memDedup{seen: map[string]bool{}} }
func (d *memDedup) First(_ context.Context, id string) (bool, error) {
	d.mu.Lock()
	defer d.mu.Unlock()
	if d.seen[id] {
		return false, nil
	}
	d.seen[id] = true
	return true, nil
}
func (d *memDedup) Forget(_ context.Context, id string) error {
	d.mu.Lock()
	defer d.mu.Unlock()
	delete(d.seen, id)
	return nil
}

func dubEvent(id, topic, data string) redisconsumer.Event {
	return redisconsumer.Event{ID: "1-0", Fields: map[string]string{"event_id": id, "topic": topic, "v": "1", "ts": "2026-11-28T10:00:00.000000Z", "user_id": "5", "data": data}}
}

const dubJSON = `{"title_id":7,"name":"Поднятие уровня","episode":3,"chat_id":4242,"lang":"ru","kind":"dub_ru","provider":"anilibria"}`

func dubBot() *testBot {
	b := newTestBot()
	b.dedup = newMemDedup()
	b.dubs.gap = time.Millisecond
	return b
}

// ---------- карточка и переключатель ----------

func dubCard(available, subscribed bool) *apiclient.TitleCard {
	c := cardFix(7, nil)
	c.DubSubscriptionAvailable, c.DubSubscribed = available, subscribed
	return c
}

func TestCardOffersTheDubSwitchOnlyWhereThereIsADub(t *testing.T) {
	for name, c := range map[string]struct {
		avail, sub bool
		want       string
	}{
		"available":  {true, false, "bd:7:1:m"},
		"subscribed": {true, true, "bd:7:0:m"},
		"none":       {false, false, ""},
	} {
		b := dubBot()
		b.api.card = dubCard(c.avail, c.sub)
		b.press("t:7:m", 50, false)
		kb := sprintMarkup(b.tg.sentOrEdited())
		if c.want == "" {
			if strings.Contains(kb, "bd:") {
				t.Errorf("%s: подписку предлагать нельзя: %s", name, kb)
			}
			continue
		}
		if !strings.Contains(kb, c.want) {
			t.Errorf("%s: нет кнопки %s: %s", name, c.want, kb)
		}
	}
}

func TestDubSwitchSendsTheTargetValueRepeatsAreSafeAndTheButtonSurvivesEntryScreens(t *testing.T) {
	b := dubBot()
	b.api.card = dubCard(true, true) // после подписки карточка придёт уже с подпиской
	b.press("bd:7:1:m", 50, false)
	b.press("bd:7:1:m", 50, false) // двойной тап
	if len(b.api.dubSubs) != 2 || b.api.dubSubs[0] != 7 || b.api.dubSubs[1] != 7 || len(b.api.dubUnsubs) != 0 {
		t.Fatalf("подписки: %v %v", b.api.dubSubs, b.api.dubUnsubs)
	}
	if len(b.tg.answers) == 0 || !strings.Contains(strings.Join(b.tg.answers, "|"), "Подписка оформлена") {
		t.Errorf("подсказка: %v", b.tg.answers)
	}
	if !strings.Contains(sprintMarkup(b.tg.sentOrEdited()), "bd:7:0:m") {
		t.Errorf("после подписки кнопка предлагает отписаться: %s", sprintMarkup(b.tg.sentOrEdited()))
	}
	// экран записи дневника (после смены серии) не теряет кнопку: флаги помнятся с момента показа карточки
	b.api.patchRes = entryFix(7, apiclient.Watching, 5, p(int32(24)))
	b.press("p:7:5:m", 50, true)
	if !strings.Contains(sprintMarkup(b.tg.sentOrEdited()), "bd:7:0:m") {
		t.Errorf("кнопка подписки на экране записи: %s", sprintMarkup(b.tg.sentOrEdited()))
	}
	// отписка
	b.api.card = dubCard(true, false)
	b.press("bd:7:0:m", 50, false)
	if len(b.api.dubUnsubs) != 1 {
		t.Fatalf("отписка: %v", b.api.dubUnsubs)
	}
	// испорченные кнопки не доходят до API
	before := len(b.api.dubSubs)
	b.press("bd:7:2:m", 50, false)
	b.press("bd:0:1:m", 50, false)
	if len(b.api.dubSubs) != before {
		t.Error("недопустимое значение и пустой тайтл отклоняются в боте")
	}
}

func TestDubSwitchErrorsAreTreatedByKind(t *testing.T) {
	b := dubBot()
	b.api.dubSubErr = problem("limit_exceeded", 429, map[string]any{"limit": 3, "used": 3})
	b.press("bd:7:1:m", 50, false)
	if !strings.Contains(b.tg.shownText(), "Pro") && !strings.Contains(b.tg.shownText(), "лимит") {
		t.Errorf("экран лимита: %q", b.tg.shownText())
	}
	for code, want := range map[string]string{"conflict": "нет русской озвучки", "not_found": "недоступны"} {
		b := dubBot()
		b.api.dubSubErr = problem(code, 409, nil)
		b.press("bd:7:1:m", 50, false)
		if !strings.Contains(strings.Join(b.tg.answers, "|"), want) {
			t.Errorf("%s: подсказка %v", code, b.tg.answers)
		}
	}
}

func TestDubListAndTheDisabledFeature(t *testing.T) {
	b := dubBot()
	b.api.dubList = &apiclient.DubSubscriptions{
		Items: []apiclient.DubSubscription{{Title: apiclient.TitleBrief{Id: 7, Name: "Поднятие уровня"}}},
		Limit: p(int64(3)), Used: 1,
	}
	b.say("/dub")
	text, kb := b.tg.shownText(), sprintMarkup(b.tg.sentOrEdited())
	if !strings.Contains(text, "Подписки на русскую озвучку (1 / 3)") || !strings.Contains(kb, "t:7:d") {
		t.Errorf("список подписок: %q %s", text, kb)
	}
	// «назад» из карточки, открытой из списка, ведёт в список
	if backCallback("d") != actDubList {
		t.Errorf("токен возврата в список: %q", backCallback("d"))
	}
	// функция выключена: API отвечает not_found
	off := dubBot()
	off.api.dubListErr = problem("not_found", 404, nil)
	off.say("/dub")
	if !strings.Contains(off.tg.shownText(), "сейчас недоступны") {
		t.Errorf("выключенная функция: %q", off.tg.shownText())
	}
}

// ---------- уведомление ----------

func TestDubNotificationIsSentOnceWithTheTitleAndEpisodeAndNothingElse(t *testing.T) {
	b := dubBot()
	ev := dubEvent("evt-1", topicDubReleased, dubJSON)
	if err := b.handleDomainEvent(context.Background(), ev); err != nil {
		t.Fatal(err)
	}
	// повторная доставка того же события второго сообщения не даёт
	if err := b.handleDomainEvent(context.Background(), ev); err != nil {
		t.Fatal(err)
	}
	if len(b.tg.sent) != 1 {
		t.Fatalf("одно уведомление, отправлено %d", len(b.tg.sent))
	}
	m := b.tg.sent[0]
	if m.ChatID != int64(4242) || !strings.Contains(m.Text, "Вышла 3 серия") || !strings.Contains(m.Text, "Поднятие уровня") {
		t.Errorf("сообщение: %+v", m)
	}
	kb := sprintMarkup(m.ReplyMarkup)
	if !strings.Contains(kb, "t:7:m") || strings.Contains(strings.ToLower(m.Text+kb), "http") {
		t.Errorf("кнопка перехода к тайтлу в боте и никаких ссылок: %q %s", m.Text, kb)
	}
}

func TestOtherDomainEventsAndBrokenOnesAreIgnoredAndTransientFailuresAreRetried(t *testing.T) {
	b := dubBot()
	for _, ev := range []redisconsumer.Event{
		dubEvent("a", "diary.entry_added", `{"title_id":7}`),
		dubEvent("b", topicDubReleased, `{"title_id":7}`), // нет чата
		dubEvent("c", topicDubReleased, `not json`),
		{ID: "9-0", Fields: map[string]string{"junk": "1"}},
	} {
		if err := b.handleDomainEvent(context.Background(), ev); err != nil {
			t.Errorf("такое событие молча пропускается, а не ломает потребителя: %v", err)
		}
	}
	if len(b.tg.sent) != 0 {
		t.Fatalf("ничего не отправлено: %d", len(b.tg.sent))
	}
	// пользователь заблокировал бота: событие закрыто без повтора
	b.tg.sendErr = errors.New("Forbidden: bot was blocked by the user")
	if err := b.handleDomainEvent(context.Background(), dubEvent("d", topicDubReleased, dubJSON)); err != nil {
		t.Errorf("блокировка не повод повторять: %v", err)
	}
	// отказ доставки сообщается хабу: сайт и воркер видят, что писать этому пользователю нельзя
	if got := lastBlocked(b.api); got == nil || got.Event != apiclient.BotEventBlocked {
		t.Errorf("хаб должен узнать о блокировке: %+v", got)
	}
	// временный сбой: событие вернётся в очередь и после восстановления дойдёт ровно один раз
	b.tg.sendErr = errors.New("dial tcp: i/o timeout")
	ev := dubEvent("e", topicDubReleased, dubJSON)
	if err := b.handleDomainEvent(context.Background(), ev); err == nil {
		t.Fatal("временный сбой должен вернуть ошибку, чтобы событие осталось в очереди")
	}
	b.tg.sendErr = nil
	if err := b.handleDomainEvent(context.Background(), ev); err != nil {
		t.Fatal(err)
	}
	if err := b.handleDomainEvent(context.Background(), ev); err != nil {
		t.Fatal(err)
	}
	if len(b.tg.sent) != 1 {
		t.Fatalf("после сбоя уведомление ровно одно: %d", len(b.tg.sent))
	}
}

func TestNotificationsAreThrottledBelowTheTelegramLimits(t *testing.T) {
	b := newTestBot()
	b.dedup = newMemDedup()
	b.dubs.gap = 30 * time.Millisecond
	started := time.Now()
	for i := range 5 {
		id := string(rune('a' + i))
		if err := b.handleDomainEvent(context.Background(), dubEvent(id, topicDubReleased, dubJSON)); err != nil {
			t.Fatal(err)
		}
	}
	if elapsed := time.Since(started); elapsed < 4*30*time.Millisecond {
		t.Errorf("пять уведомлений ушли за %v: промежуток между сообщениями не выдержан", elapsed)
	}
	if len(b.tg.sent) != 5 {
		t.Errorf("отправлено %d", len(b.tg.sent))
	}
}

// lastBlocked — последнее состояние, которое бот сообщил хабу (нужен собственный тип заглушки API).
func lastBlocked(api HubAPI) *apiclient.BotStateRequest {
	f, ok := api.(*fakeAPI)
	if !ok {
		return nil
	}
	f.mu.Lock()
	defer f.mu.Unlock()
	if len(f.states) == 0 {
		return nil
	}
	return &f.states[len(f.states)-1]
}
