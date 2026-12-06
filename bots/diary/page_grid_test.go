package main

import (
	"fmt"
	"strconv"
	"strings"
	"testing"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

// Лимиты клавиатуры, принятые владельцем: не больше 10 кнопок в ряду и 10 рядов.
const (
	tgMaxRowButtons = 10
	tgMaxRows       = 10
	tgMaxButtons    = 100
)

func checkKeyboardLimits(t *testing.T, name string, rows [][]Button) {
	t.Helper()
	if len(rows) > tgMaxRows {
		t.Errorf("%s: %d рядов, не больше %d", name, len(rows), tgMaxRows)
	}
	n := 0
	for i, r := range rows {
		if len(r) == 0 || len(r) > tgMaxRowButtons {
			t.Errorf("%s: в ряду %d кнопок (%d), нужно 1..%d", name, len(r), i, tgMaxRowButtons)
		}
		for _, b := range r {
			n++
			if len(b.Data) > maxCallbackData {
				t.Errorf("%s: callback_data %q длиннее 64 байт", name, b.Data)
			}
			if b.Text == "" {
				t.Errorf("%s: кнопка без подписи", name)
			}
		}
	}
	if n > tgMaxButtons {
		t.Errorf("%s: %d кнопок, не больше %d", name, n, tgMaxButtons)
	}
}

func TestThePageGridNeverExceedsTheKeyboardLimitsForAnyNumberOfPages(t *testing.T) {
	page := func(n int) string { return cbData(actFranchise, "shikimori", "52299", strconv.Itoa(n), "2") }
	blockData := func(b int) string { return cbData(actFranchisePages, "shikimori", "52299", "1", "2", strconv.Itoa(b)) }
	for _, total := range []int{1, 2, 9, 10, 11, 49, 50, 51, 99, 100, 101, 250, 1000, 5000} {
		blocks := (total + gridPerBlock - 1) / gridPerBlock
		seen := map[int]int{}
		for block := 0; block < blocks; block++ {
			rows := pageGrid("ru", total, 1, block, page, blockData)
			// вместе с рядом навигации (Назад · Меню), который добавляет withNav к любому экрану
			full := withNav("ru", View{Rows: rows}, "t:7:m").Rows
			checkKeyboardLimits(t, fmt.Sprintf("total=%d block=%d", total, block), full)
			numbers := 0
			for _, r := range rows {
				for _, b := range r {
					if n, err := strconv.Atoi(b.Text); err == nil {
						seen[n]++
						numbers++
						if b.Data != page(n) {
							t.Errorf("кнопка %d ведёт не на свою страницу: %q", n, b.Data)
						}
					}
				}
			}
			want := min(gridPerBlock, total-block*gridPerBlock)
			if numbers != want {
				t.Errorf("total=%d block=%d: номеров %d, ждали %d", total, block, numbers, want)
			}
			last := rows[len(rows)-1]
			if blocks > 1 {
				if len(last) != 2 {
					t.Errorf("total=%d: внизу ряд из двух стрелок, а не %v", total, last)
				}
			} else if len(last) == 2 && last[0].Text == "■" {
				t.Errorf("total=%d: одному блоку стрелки не нужны", total)
			}
		}
		for n := 1; n <= total; n++ {
			if seen[n] != 1 {
				t.Errorf("total=%d: страница %d встречается %d раз", total, n, seen[n])
				break
			}
		}
	}
}

func TestThePageGridArrowsPageThroughBlocksAndHighlightTheCurrentPage(t *testing.T) {
	page := func(n int) string { return "p" + strconv.Itoa(n) }
	blockData := func(b int) string { return "b" + strconv.Itoa(b) }
	rows := pageGrid("ru", 120, 7, 0, page, blockData)
	arrows := rows[len(rows)-1]
	if arrows[0].Text != "■" || arrows[0].Data != actNop || arrows[1].Text != ":next: 51–100" || arrows[1].Data != "b1" {
		t.Errorf("первый блок: назад некуда, вперёд — 51–100: %+v", arrows)
	}
	mid := pageGrid("ru", 120, 7, 1, page, blockData)
	if a := mid[len(mid)-1]; a[0].Text != ":prev: 1–50" || a[0].Data != "b0" || a[1].Text != ":next: 101–120" || a[1].Data != "b2" {
		t.Errorf("средний блок: %+v", a)
	}
	end := pageGrid("ru", 120, 7, 2, page, blockData)
	if a := end[len(end)-1]; a[0].Text != ":prev: 51–100" || a[1].Text != "■" || a[1].Data != actNop {
		t.Errorf("последний блок: %+v", a)
	}
	if len(end) != 3 || len(end[0]) != 10 || end[1][len(end[1])-1].Text != "120" && end[1][0].Text != "111" {
		t.Errorf("последний блок — страницы 101–120 двумя рядами: %d рядов", len(end))
	}
	// текущая страница выделена только в своём блоке
	for _, r := range rows[:len(rows)-1] {
		for _, b := range r {
			if (b.Text == "7") != (b.Style == stylePrimary) {
				t.Errorf("выделена должна быть только страница 7: %+v", b)
			}
		}
	}
	for _, r := range mid[:len(mid)-1] {
		for _, b := range r {
			if b.Style != "" {
				t.Errorf("в блоке без текущей страницы выделений нет: %+v", b)
			}
		}
	}
	// блок за пределами и страниц меньше одной не ломают сборку
	if got := pageGrid("ru", 0, 1, 9, page, blockData); len(got) != 1 || len(got[0]) != 1 {
		t.Errorf("страниц нет: %v", got)
	}
	if got := pageGrid("ru", 120, 1, -5, page, blockData); got[0][0].Text != "1" {
		t.Errorf("отрицательный блок — первый: %v", got[0][0])
	}
}

func TestPagesAndBlocksAreCountedFromTheTotal(t *testing.T) {
	for total, want := range map[int64]int{0: 1, 1: 1, 8: 1, 9: 2, 16: 2, 17: 3, 400: 50, 401: 51} {
		if got := pagesOf(total, 8); got != want {
			t.Errorf("pagesOf(%d)=%d, ждали %d", total, got, want)
		}
	}
	for page, want := range map[int]int{0: 0, 1: 0, 50: 0, 51: 1, 100: 1, 101: 2} {
		if got := blockOf(page); got != want {
			t.Errorf("blockOf(%d)=%d, ждали %d", page, got, want)
		}
	}
}

func bigFranchise(total int64) *apiclient.FranchisePage {
	var items []apiclient.SourceHit
	for i := 0; i < perPage; i++ {
		items = append(items, hit("shikimori", strconv.Itoa(60000+i), fmt.Sprintf("Сезон %d", i+1)))
	}
	return &apiclient.FranchisePage{Source: "shikimori", Status: apiclient.SearchStatusOk, Page: 1, Total: total, HasMore: total > perPage, Items: items}
}

func sentKeyboard(b *testBot) [][]models.InlineKeyboardButton { return lastKeyboard(b) }

func TestThePageNumberInTheFranchiseOpensTheGridAndANumberClosesIt(t *testing.T) {
	b := franchiseBot()
	b.api.franchiseRes["shikimori:52299"] = bigFranchise(8*7 + 3) // 8 страниц
	b.press("fr:shikimori:52299:3:2", 50, false)
	kb := lastKB(b)
	if !strings.Contains(kb, "3|fg:shikimori:52299:3:2:0|") {
		t.Fatalf("номер страницы раскрывает развёртку: %s", kb)
	}
	b.press("fg:shikimori:52299:3:2:0", 50, false)
	rows := sentKeyboard(b)
	var plain [][]Button
	for _, r := range rows {
		var pr []Button
		for _, bt := range r {
			pr = append(pr, Button{Text: bt.Text, Data: bt.CallbackData, Style: bt.Style})
		}
		plain = append(plain, pr)
	}
	checkKeyboardLimits(t, "franchise grid", plain)
	got := lastKB(b)
	for _, want := range []string{"1|fr:shikimori:52299:1:2|", "8|fr:shikimori:52299:8:2|", "3|fr:shikimori:52299:3:2|primary"} {
		if !strings.Contains(got, want) {
			t.Errorf("нет %q в\n%s", want, got)
		}
	}
	if strings.Contains(got, "Сезон 1|") {
		t.Errorf("пока выбираем страницу, участников в клавиатуре нет:\n%s", got)
	}
	if !strings.Contains(b.tg.shownText(), "Страница 3 из 8") {
		t.Errorf("подпись над номерами: %q", b.tg.shownText())
	}
	// выбранный номер возвращает обычный экран с участниками
	b.press("fr:shikimori:52299:5:2", 50, false)
	if kb := lastKB(b); !strings.Contains(kb, "5|fg:shikimori:52299:5:2:0|") || strings.Contains(kb, "8|fr:shikimori:52299:8:2|") {
		t.Errorf("после выбора — обычный экран страницы 5: %s", kb)
	}
}

func TestASingleFranchisePageHasNothingToExpandAndBrokenGridButtonsAreStale(t *testing.T) {
	b := franchiseBot()
	b.press("fr:shikimori:52299:1:2", 50, false)
	if kb := lastKB(b); strings.Contains(kb, "|fg:") {
		t.Errorf("одна страница — раскрывать нечего: %s", kb)
	}
	calls := len(b.api.franchiseCalls)
	for _, bad := range []string{"fg:shikimori:52299:x:2:0", "fg:shikimori:52299:1:2:-1", "fg:Shiki:52299:1:2:0", "fg:shikimori:abc:1:2:0", "fg:shikimori:52299:0:2:0"} {
		b.press(bad, 50, false)
	}
	if len(b.api.franchiseCalls) != calls {
		t.Errorf("испорченные кнопки до API не доходят: %+v", b.api.franchiseCalls[calls:])
	}
}

// ---------- номера записей франшизы в карточке ----------

func neighborsOf(total, index int) *apiclient.EntryNeighbors {
	var ids []int64
	for i := 1; i <= total; i++ {
		ids = append(ids, int64(1000+i))
	}
	n := &apiclient.EntryNeighbors{Index: int32(index), Total: int32(total), TitleIds: ids}
	if index > 1 {
		n.PrevTitleId = &ids[index-2]
	}
	if index < total {
		n.NextTitleId = &ids[index]
	}
	return n
}

func entryCard(total, index int) cardData {
	fid := int64(5)
	e := entryFix(int64(1000+index), apiclient.Watching, 3, p(int32(12)))
	e.Title.FranchiseId = &fid
	c := cardFromEntry(e)
	c.Neighbors = neighborsOf(total, index)
	return c
}

func TestTheMiddleNavButtonOpensTheEntryNumbersAndANumberOpensThatEntry(t *testing.T) {
	c := entryCard(6, 4)
	nav := navRow("ru", c, "m")
	if len(nav) != 3 || nav[1].Text != "4 / 6" || nav[1].Data != "fh:1004:m:0" {
		t.Fatalf("середина ряда ведёт к развёртке номеров: %+v", nav)
	}
	v := cardGridView("ru", c, "m", cardOpts{}, 0)
	rows := v.Rows
	if len(rows) != 1 || len(rows[0]) != 6 {
		t.Fatalf("шесть номеров одним рядом: %+v", rows)
	}
	for i, b := range rows[0] {
		if b.Text != strconv.Itoa(i+1) || b.Data != "t:"+strconv.Itoa(1001+i)+":m" {
			t.Errorf("кнопка %d: %+v", i+1, b)
		}
		if (i+1 == 4) != (b.Style == stylePrimary) {
			t.Errorf("текущая запись выделена: %+v", b)
		}
	}
	if len(v.ClassicOnly) != 0 || len(v.Inline) != 0 {
		t.Error("в клавиатуре развёртки только номера")
	}
	// без списка записей от API (старый ответ) — обычная карточка и неактивная середина
	old := entryCard(6, 4)
	old.Neighbors.TitleIds = nil
	if nv := navRow("ru", old, "m"); nv[1].Data != actNop {
		t.Errorf("без списка записей середина ничего не делает: %+v", nv[1])
	}
	if got := cardGridView("ru", old, "m", cardOpts{}, 0); len(got.Rows) == 1 && got.Rows[0][0].Text == "1" {
		t.Error("без списка записей развёртки нет")
	}
}

func TestTheCardGridNeverExceedsTheKeyboardLimitsForAnyNumberOfEntries(t *testing.T) {
	for _, total := range []int{2, 9, 10, 11, 49, 50, 51, 100, 101, 300} {
		blocks := (total + gridPerBlock - 1) / gridPerBlock
		for block := 0; block < blocks; block++ {
			c := entryCard(total, min(total, 1+block*gridPerBlock))
			v := cardGridView("ru", c, "m", cardOpts{}, block)
			full := withNav("ru", v, "l.a.r.1").Rows
			checkKeyboardLimits(t, fmt.Sprintf("entries=%d block=%d", total, block), full)
		}
	}
}

func TestTheNavMiddleButtonOnTheCardOpensTheGridInTheBot(t *testing.T) {
	b := newTestBot()
	fid := int64(5)
	card := cardFix(1004, &apiclient.EntryData{Status: apiclient.Watching, Progress: 3})
	card.Title.FranchiseId = &fid
	card.Title.PosterUrl = nil // без постера экран правится текстом: клавиатуру видно в правке
	b.api.card = card
	b.api.neighbors = neighborsOf(6, 4)
	b.press("t:1004:m", 50, false)
	kb := lastKB(b)
	if !strings.Contains(kb, "4 / 6|fh:1004:m:0|") {
		t.Fatalf("середина ряда ведёт к развёртке: %s", kb)
	}
	b.press("fh:1004:m:0", 50, false)
	kb = lastKB(b)
	for _, want := range []string{"1|t:1001:m|", "4|t:1004:m|primary", "6|t:1006:m|", "↩️ Назад|"} {
		if !strings.Contains(kb, want) {
			t.Errorf("нет %q в\n%s", want, kb)
		}
	}
	if strings.Contains(kb, "|dl:") || strings.Contains(kb, "|rm:") {
		t.Errorf("пока выбираем запись, остальных кнопок нет:\n%s", kb)
	}
	// выбранный номер — карточка этой записи
	next := cardFix(1002, &apiclient.EntryData{Status: apiclient.Planned})
	next.Title.PosterUrl = nil
	b.api.card = next
	b.press("t:1002:m", 50, false)
	if b.api.called("Title") < 3 {
		t.Error("карточка выбранной записи запрошена")
	}
	// испорченные кнопки до API не доходят
	calls := b.api.called("Title")
	for _, bad := range []string{"fh:0:m:0", "fh:1004:m:x", "fh:1004:m:-2"} {
		b.press(bad, 50, false)
	}
	if b.api.called("Title") != calls {
		t.Errorf("испорченные кнопки не должны запрашивать карточку: %d -> %d", calls, b.api.called("Title"))
	}
}
