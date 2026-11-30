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
	if arrows[0].Text != "■" || arrows[0].Data != actNop || arrows[1].Text != "51–100 ▶" || arrows[1].Data != "b1" {
		t.Errorf("первый блок: назад некуда, вперёд — 51–100: %+v", arrows)
	}
	mid := pageGrid("ru", 120, 7, 1, page, blockData)
	if a := mid[len(mid)-1]; a[0].Text != "◀ 1–50" || a[0].Data != "b0" || a[1].Text != "101–120 ▶" || a[1].Data != "b2" {
		t.Errorf("средний блок: %+v", a)
	}
	end := pageGrid("ru", 120, 7, 2, page, blockData)
	if a := end[len(end)-1]; a[0].Text != "◀ 51–100" || a[1].Text != "■" || a[1].Data != actNop {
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
	return &apiclient.FranchisePage{Source: "shikimori", Status: apiclient.Ok, Page: 1, Total: total, HasMore: total > perPage, Items: items}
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
