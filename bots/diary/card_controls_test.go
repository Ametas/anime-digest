package main

import (
	"context"
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

func ongoingEntry(progress int32) *apiclient.Entry {
	e := entryFix(7, apiclient.Watching, progress, p(int32(24)))
	e.Title.ReleaseStatus = "ongoing"
	e.Title.EpisodesAired = 10
	return e
}

func TestAllFiveEpisodeButtonsSitInOneRowAndInertOnesStayInPlace(t *testing.T) {
	v := cardView("ru", cardFromEntry(entryFix(7, apiclient.Watching, 14, p(int32(24)))), "m", cardOpts{})
	if len(v.Inline) != 1 || len(v.Inline[0]) != 5 {
		t.Fatalf("один ряд из пяти кнопок: %+v", v.Inline)
	}
	var texts []string
	for _, b := range v.Inline[0] {
		texts = append(texts, b.Text)
	}
	if strings.Join(texts, "|") != "С нуля|−1|Серия|+1|Просмотрено" {
		t.Errorf("порядок и подписи: %v", texts)
	}
	for _, b := range v.Inline[0] {
		if strings.ContainsAny(b.Text, "⏮⏭✏") {
			t.Errorf("подписи текстовые, без значков: %q", b.Text)
		}
	}
	// в начале: «С нуля» и «−1» на месте, но не реагируют
	start := cardView("ru", cardFromEntry(entryFix(7, apiclient.Planned, 0, p(int32(24)))), "m", cardOpts{})
	if len(start.Inline[0]) != 5 || start.Inline[0][0].Data != actNop || start.Inline[0][1].Data != actNop {
		t.Errorf("в начале крайние неактивны: %+v", start.Inline[0])
	}
	// в конце: «+1» и «Просмотрено» неактивны
	end := cardView("ru", cardFromEntry(entryFix(7, apiclient.Completed, 24, p(int32(24)))), "m", cardOpts{})
	if end.Inline[0][3].Data != actNop || end.Inline[0][4].Data != actNop || end.Inline[0][0].Data == actNop {
		t.Errorf("в конце неактивны «+1» и «Просмотрено»: %+v", end.Inline[0])
	}
}

func TestTheEpisodeCanBeTypedAndTheApiDecidesWhetherItIsAllowed(t *testing.T) {
	b := newTestBot()
	b.api.entry = ongoingEntry(3)
	b.press("pn:7:m", 50, true)
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != fsmEpisode || fsm.TitleID != 7 {
		t.Fatalf("ждём номер серии: %+v", fsm)
	}
	if !strings.Contains(b.tg.shownText(), "от 0 до") {
		t.Errorf("приглашение: %q", b.tg.shownText())
	}
	// не число — подсказка, ожидание остаётся, до API не доходит
	b.say("седьмая")
	if len(b.api.patches) != 0 || !strings.Contains(b.tg.shownText(), "целое число") {
		t.Errorf("не число: %q %+v", b.tg.shownText(), b.api.patches)
	}
	// число уходит целевым значением
	b.api.patchRes = ongoingEntry(7)
	b.say("7")
	if len(b.api.patches) != 1 || b.api.patches[0] != (patchCall{7, `{"progress":7}`}) {
		t.Fatalf("целевое значение: %+v", b.api.patches)
	}
	if fsm, _ := b.store.FSM(context.Background(), testUser); fsm.Kind != "" {
		t.Errorf("ожидание закончилось: %+v", fsm)
	}
	// API отказал (серия ещё не вышла): ожидание сохраняется, подсказка про серию
	b2 := newTestBot()
	b2.api.entry = ongoingEntry(3)
	b2.press("pn:7:m", 50, true)
	b2.api.patchErr = problem("invalid_payload", 400, nil)
	b2.say("20")
	if fsm, _ := b2.store.FSM(context.Background(), testUser); fsm.Kind != fsmEpisode {
		t.Errorf("после отказа ждём снова: %+v", fsm)
	}
	if !strings.Contains(b2.tg.shownText(), "ещё не вышла") {
		t.Errorf("подсказка: %q", b2.tg.shownText())
	}
}

func TestRatingRowAppearsOnlyWithARatingAndTheRateButtonSitsNextToTheNote(t *testing.T) {
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e.Rating, e.Note = nil, nil
	v := cardView("ru", cardFromEntry(e), "m", cardOpts{})
	if strings.Contains(v.Rich, "Моя оценка") {
		t.Errorf("оценки нет — строки нет: %s", v.Rich)
	}
	// «Оценить» и «Добавить заметку» — в одном ряду
	var same bool
	for _, r := range v.Rows {
		if len(r) == 2 && r[0].Text == ":star: Оценить" && strings.Contains(r[1].Text, "Добавить заметку") {
			same = true
		}
	}
	if !same {
		t.Errorf("кнопки в одном ряду: %+v", v.Rows)
	}
	// есть оценка — строка с кнопкой «Изм.», кнопки «Оценить» нет; заметки нет — «Добавить заметку» осталась одна
	r := int32(8)
	e.Rating = &r
	v = cardView("ru", cardFromEntry(e), "m", cardOpts{})
	if !strings.Contains(v.Rich, "Моя оценка") || !strings.Contains(v.Rich, `data="rm:7:m">Изм.`) {
		t.Errorf("строка оценки: %s", v.Rich)
	}
	for _, row := range v.Rows {
		for _, bt := range row {
			if bt.Text == ":star: Оценить" {
				t.Errorf("оценка есть — кнопки «Оценить» нет")
			}
		}
	}
}

func TestPrevNextRowAppearsOnlyInsideAFranchiseAndEdgesDoNothing(t *testing.T) {
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	fid := int64(5)
	e.Title.FranchiseId = &fid
	prev, next := int64(6), int64(8)
	c := cardFromEntry(e)
	c.Neighbors = &apiclient.EntryNeighbors{Index: 2, Total: 3, PrevTitleId: &prev, NextTitleId: &next}
	v := cardView("ru", c, "l.w.r.1", cardOpts{})
	if len(v.Rows) == 0 {
		t.Fatal("нет рядов")
	}
	nav := v.Rows[0]
	if len(nav) != 3 || nav[0].Data != "t:6:l.w.r.1" || nav[1].Text != "2 / 3" || nav[2].Data != "t:8:l.w.r.1" {
		t.Errorf("Пред / номер / След: %+v", nav)
	}
	// первая запись: «Пред» на месте, но не реагирует
	c.Neighbors = &apiclient.EntryNeighbors{Index: 1, Total: 3, NextTitleId: &next}
	nav = cardView("ru", c, "m", cardOpts{}).Rows[0]
	if nav[0].Data != actNop || nav[2].Data != "t:8:m" {
		t.Errorf("первая запись: %+v", nav)
	}
	// не во франшизе (или запись одна) — ряда нет
	for _, n := range []*apiclient.EntryNeighbors{nil, {}, {Index: 1, Total: 1}} {
		c.Neighbors = n
		for _, r := range cardView("ru", c, "m", cardOpts{}).Rows {
			for _, bt := range r {
				if strings.Contains(bt.Text, "Пред") || strings.Contains(bt.Text, "След") {
					t.Errorf("вне франшизы переходов нет: %+v", r)
				}
			}
		}
	}
}

func TestTheBotAsksTheApiForNeighborsOnlyForAFranchiseEntry(t *testing.T) {
	b := newTestBot()
	e := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	b.api.patchRes = e
	b.press("p:7:3:m", 50, true)
	if b.api.called("EntryNeighbors") != 0 {
		t.Errorf("без франшизы соседей не спрашиваем")
	}
	fid := int64(5)
	e2 := entryFix(7, apiclient.Watching, 3, p(int32(12)))
	e2.Title.FranchiseId = &fid
	b.api.patchRes = e2
	b.api.neighbors = &apiclient.EntryNeighbors{Index: 1, Total: 2, NextTitleId: p(int64(8))}
	b.press("p:7:3:m", 50, true)
	if b.api.called("EntryNeighbors") != 1 || !strings.Contains(sprintMarkup(lastCaptionMarkup(b)), "t:8:m") {
		t.Errorf("соседи запрошены, кнопка «След» есть: %d", b.api.called("EntryNeighbors"))
	}
}

func lastCaptionMarkup(b *testBot) any {
	if n := len(b.tg.captions); n > 0 {
		return b.tg.captions[n-1].ReplyMarkup
	}
	if n := len(b.tg.edits); n > 0 {
		return b.tg.edits[n-1].ReplyMarkup
	}
	if n := len(b.tg.sent); n > 0 {
		return b.tg.sent[n-1].ReplyMarkup
	}
	return nil
}

func TestAddWholeFranchiseButtonIsHiddenWhenEverythingShownIsAdded(t *testing.T) {
	f := franchiseFix() // два тайтла в дневнике, один нет
	v := franchiseDiaryView("ru", f, "m", backFranchiseView(7, "m"), false)
	found := false
	for _, b := range allButtons(v) {
		if b.Text == ":add: Добавить всю франшизу" {
			found = true
		}
		if b.Text == "Добавить весь состав" {
			t.Errorf("кнопка переименована")
		}
	}
	if !found {
		t.Errorf("есть непросмотренное — кнопка есть")
	}
	done := apiclient.Planned
	f.Titles[2].Status = &done
	for _, b := range allButtons(franchiseDiaryView("ru", f, "m", backFranchiseView(7, "m"), false)) {
		if strings.Contains(b.Text, "Добавить") {
			t.Errorf("всё из фильтра уже в дневнике — кнопки нет: %+v", b)
		}
	}
}
