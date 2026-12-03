package main

import (
	"context"
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

func linkedCard(status string) cardData {
	c := cardFromEntry(entryFix(7, apiclient.Watching, 3, p(int32(24))))
	c.Note = p("Хорошо идёт")
	c.LinkKnown = true
	c.Link = &apiclient.WatchLink{Url: "https://site.example/watch/7", Host: "site.example", Status: status}
	return c
}

func buttonsOf(rows [][]Button) []Button {
	var out []Button
	for _, r := range rows {
		out = append(out, r...)
	}
	return out
}

func TestTheLinkButtonSitsBetweenTheEpisodeRowAndTheNoteBlock(t *testing.T) {
	c := linkedCard(apiclient.SiteApproved)
	rich := cardView("ru", c, "m", cardOpts{}).Rich
	episodes := strings.Index(rich, "Просмотрено")
	link := strings.Index(rich, "https://site.example/watch/7")
	note := strings.Index(rich, "Заметка")
	if episodes < 0 || link < 0 || note < 0 || !(episodes < link && link < note) {
		t.Fatalf("порядок: серии %d < ссылка %d < заметка %d\n%s", episodes, link, note, rich)
	}
	if !strings.Contains(rich, "Изм.") {
		t.Error("у ссылки есть кнопка изменения")
	}

	// без rich: тот же ряд — первым среди дополнительных рядов, сразу под рядом серий
	v := cardView("ru", c, "m", cardOpts{})
	if len(v.ClassicOnly) == 0 || len(v.ClassicOnly[0]) != 2 || v.ClassicOnly[0][0].URL != "https://site.example/watch/7" ||
		v.ClassicOnly[0][1].Data != "lk:7:m" {
		t.Errorf("классический ряд ссылки: %+v", v.ClassicOnly)
	}
	if !strings.Contains(v.ClassicOnly[0][0].Text, ":link:") || !strings.Contains(v.ClassicOnly[0][0].Text, "site.example") {
		t.Errorf("подпись кнопки ссылки: %q", v.ClassicOnly[0][0].Text)
	}
}

func TestAPendingSiteStillShowsTheLink(t *testing.T) {
	pending := cardView("ru", linkedCard(apiclient.SitePending), "m", cardOpts{})
	if pending.ClassicOnly[0][0].URL == "" {
		t.Errorf("пока сайт на проверке, ссылка работает: %+v", pending.ClassicOnly[0])
	}
}

func TestWithoutALinkTheCardOffersToAddOneAndWithoutAnAnswerOffersNothing(t *testing.T) {
	c := cardFromEntry(entryFix(7, apiclient.Watching, 3, p(int32(24))))
	c.LinkKnown = true
	var add []Button
	for _, r := range cardView("ru", c, "m", cardOpts{}).Rows {
		for _, bt := range r {
			if bt.Data == "la:7:m" {
				add = r
			}
		}
	}
	if add == nil || !strings.Contains(add[len(add)-1].Text, "Добавить ссылку") {
		t.Fatalf("кнопка «Добавить ссылку» есть: %+v", add)
	}
	if rich := cardView("ru", c, "m", cardOpts{}).Rich; strings.Contains(rich, ":link:") {
		t.Error("ряда ссылки нет, пока ссылки нет")
	}

	c.LinkKnown = false // API не ответил: состояние неизвестно, «Добавить» поверх существующей ссылки её бы заменило
	for _, bt := range buttonsOf(cardView("ru", c, "m", cardOpts{}).Rows) {
		if bt.Data == "la:7:m" || bt.Data == "lk:7:m" {
			t.Errorf("без ответа API кнопок ссылки нет: %+v", bt)
		}
	}
}

func TestTheLinkIsNeverShownOnTheJustCompletedScreenOrOutsideTheDiary(t *testing.T) {
	c := linkedCard(apiclient.SiteApproved)
	v := cardView("ru", c, "m", cardOpts{JustCompleted: true})
	if strings.Contains(v.Rich, "site.example") {
		t.Error("на экране поздравления ссылки нет")
	}
	out := cardData{ID: 7, Name: "X"}
	out.Link, out.LinkKnown = c.Link, true
	if strings.Contains(cardView("ru", out, "m", cardOpts{}).Rich, "site.example") {
		t.Error("тайтл не из дневника — без ссылки")
	}
}

func TestAddingALinkTakesTheNextTextAndReturnsToTheCard(t *testing.T) {
	b := newTestBot()
	b.api.entry = entryFix(7, apiclient.Watching, 3, p(int32(24)))
	b.api.card = cardFix(7, &apiclient.EntryData{Status: apiclient.Watching, Progress: 3})

	b.press("la:7:m", 50, true)
	fsm, _ := b.store.FSM(context.Background(), testUser)
	if fsm.Kind != fsmLink || fsm.TitleID != 7 || fsm.Back != "m" {
		t.Fatalf("ждём ссылку: %+v", fsm)
	}

	b.say("WWW.Site.Example/watch/7")
	if len(b.api.watchPuts) != 1 || b.api.watchPuts[0] != "WWW.Site.Example/watch/7" {
		t.Fatalf("текст уходит в API как есть, разбор там: %v", b.api.watchPuts)
	}
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != "" {
		t.Errorf("после сохранения ожидания нет: %+v", fsm)
	}
	if b.api.called("WatchLinkGet") == 0 {
		t.Error("карточка после сохранения запрашивает ссылку")
	}
}

func TestABadLinkKeepsWaitingWithAHint(t *testing.T) {
	b := newTestBot()
	b.api.entry = entryFix(7, apiclient.Watching, 3, p(int32(24)))
	b.api.watchPutErr = problem("invalid_payload", 400, nil)
	b.press("la:7:m", 50, true)
	b.say("javascript:alert(1)")
	fsm, _ := b.store.FSM(context.Background(), testUser)
	if fsm.Kind != fsmLink {
		t.Fatalf("ожидание ссылки сохраняется: %+v", fsm)
	}
	if !strings.Contains(b.tg.shownText(), "Не похоже на подходящую ссылку") {
		t.Errorf("нужна подсказка: %s", b.tg.shownText())
	}
}

func TestARejectedSiteIsExplainedAndTheBotKeepsWaiting(t *testing.T) {
	b := newTestBot()
	b.api.entry = entryFix(7, apiclient.Watching, 3, p(int32(24)))
	b.api.watchPutErr = problem("conflict", 409, nil)
	b.press("la:7:m", 50, true)
	b.say("https://bad.example/x")
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != fsmLink {
		t.Fatalf("можно прислать другую ссылку: %+v", fsm)
	}
	if !strings.Contains(b.tg.shownText(), "не прошёл проверку модераторов") {
		t.Errorf("нужно объяснение: %s", b.tg.shownText())
	}
}

func TestTheLinkMenuChangesOrDeletesAndAMissingLinkGoesStraightToInput(t *testing.T) {
	b := newTestBot()
	b.api.entry = entryFix(7, apiclient.Watching, 3, p(int32(24)))
	b.api.card = cardFix(7, &apiclient.EntryData{Status: apiclient.Watching, Progress: 3})
	b.api.watchLink = &apiclient.WatchLink{Url: "https://site.example/watch/7", Host: "site.example", Status: apiclient.SitePending}

	b.press("lk:7:m", 50, true)
	text := b.tg.shownText()
	for _, want := range []string{"https://site.example/watch/7", "ещё проверяют"} {
		if !strings.Contains(text, want) {
			t.Errorf("в меню ссылки нет %q: %s", want, text)
		}
	}

	b.press("ld:7:m", 50, true)
	if len(b.api.watchDeletes) != 1 || b.api.watchDeletes[0] != 7 {
		t.Fatalf("ссылка не удалена: %v", b.api.watchDeletes)
	}

	b.press("lk:7:m", 50, true) // ссылки уже нет: сразу ввод
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != fsmLink {
		t.Errorf("без ссылки «Изм.» ведёт к вводу: %+v", fsm)
	}
}

func TestLinkCallbacksFitTelegramLimitsAndAreKnownToTheParser(t *testing.T) {
	for _, d := range []string{cbData(actLinkMenu, "123456", "m"), cbData(actLinkAsk, "123456", "m"), cbData(actLinkDel, "123456", "m")} {
		if _, ok := parseCallback(d); !ok || len(d) > maxCallbackData {
			t.Errorf("callback %q не разбирается или длинный", d)
		}
	}
	if _, ok := parseCallback("la:7"); ok {
		t.Error("неверное число аргументов — испорченная кнопка")
	}
}

// «Назад» после работы со ссылкой ведёт на экран перед карточкой, а не на ту же карточку или на экран ссылки.
func TestBackAfterTheLinkFlowSkipsTheCardAndTheLinkScreens(t *testing.T) {
	flows := map[string]func(b *testBot){
		"сохранение ссылки": func(b *testBot) {
			b.press("la:7:m", 50, true)
			b.say("site.example/watch")
		},
		"отмена ввода": func(b *testBot) {
			b.press("la:7:m", 50, true)
			b.press("t:7:m", 50, true) // «Отмена» на экране ввода
		},
		"изменение через меню": func(b *testBot) {
			b.api.watchLink = &apiclient.WatchLink{Url: "https://site.example/a", Host: "site.example", Status: apiclient.SiteApproved}
			b.press("lk:7:m", 50, true)
			b.press("la:7:m", 50, true)
			b.say("other.example/b")
		},
		"удаление": func(b *testBot) {
			b.api.watchLink = &apiclient.WatchLink{Url: "https://site.example/a", Host: "site.example", Status: apiclient.SiteApproved}
			b.press("lk:7:m", 50, true)
			b.press("ld:7:m", 50, true)
		},
	}
	for name, flow := range flows {
		t.Run(name, func(t *testing.T) {
			b := newTestBot()
			b.api.entry = entryFix(7, apiclient.Watching, 3, p(int32(24)))
			b.api.card = cardFix(7, &apiclient.EntryData{Status: apiclient.Watching, Progress: 3})
			b.press("m", 50, false)
			b.press("t:7:m", 50, false) // карточка
			flow(b)
			if cur, _ := b.store.NavCurrent(context.Background(), testUser); cur != "t:7:m" {
				t.Fatalf("после ссылки текущий экран — карточка: %q", cur)
			}
			if prev, _, _ := b.store.NavPeek(context.Background(), testUser); prev == "t:7:m" || isLinkScreen(prev) {
				t.Fatalf("в стеке не должно быть карточки и экранов ссылки: %q", prev)
			}
			b.press("bk", 50, false)
			if !strings.Contains(b.tg.shownText(), "Дневник просмотра") {
				t.Errorf("«Назад» ведёт на экран перед карточкой (меню): %q", b.tg.shownText())
			}
		})
	}
}

func TestAnAnnouncementHasNoProgressRowAndNoEpisodeButtons(t *testing.T) {
	c := linkedCard(apiclient.SiteApproved)
	c.ReleaseStatus = "anons"
	v := cardView("ru", c, "m", cardOpts{})
	if strings.Contains(v.Rich, "Прогресс") {
		t.Errorf("у анонса нет строки прогресса: %s", v.Rich)
	}
	for _, bt := range append(buttonsOf(v.ClassicOnly), buttonsOf(v.Rows)...) {
		if bt.Text == "Серия" || bt.Text == "+1" || bt.Text == "Просмотрено" || bt.Text == "С нуля" {
			t.Errorf("кнопки серий у анонса не нужны: %+v", bt)
		}
	}
	c.ReleaseStatus = "ongoing"
	ongoing := cardView("ru", c, "m", cardOpts{})
	if !strings.Contains(ongoing.Rich, "Прогресс") || !strings.Contains(ongoing.Rich, "Серия") {
		t.Error("у выходящего тайтла прогресс и кнопки серий есть")
	}
	if strings.Contains(strings.Join(cardTail("ru", cardData{InDiary: true, ReleaseStatus: "anons"}), "\n"), "Прогресс") {
		t.Error("и в текстовом режиме у анонса нет прогресса")
	}
}
