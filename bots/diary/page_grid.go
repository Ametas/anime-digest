package main

// Развёртка номеров страниц: нажатие на номер текущей страницы (середина «◂ N ▸») открывает клавиатуру со всеми номерами, чтобы перейти
// сразу на нужную. Размеры ограничены: не больше gridRowButtons кнопок в ряду и gridRows рядов номеров (gridPerBlock страниц); если страниц
// больше, показывается один блок из gridPerBlock страниц, а внизу ряд из двух стрелок листает блоки (1–50, 51–100 …).

import (
	"strconv"

	"github.com/ametas/anime-digest/libs/go/i18n"
)

const (
	gridRowButtons = 10                        // кнопок в ряду (лимит Telegram, принятый владельцем)
	gridRows       = 5                         // рядов номеров
	gridPerBlock   = gridRowButtons * gridRows // страниц в блоке
)

// pagesOf — сколько страниц при total записях по per на странице (минимум одна).
func pagesOf(total int64, per int) int {
	if total <= 0 || per <= 0 {
		return 1
	}
	return int((total + int64(per) - 1) / int64(per))
}

// blockOf — номер блока (с нуля), в котором лежит страница page (с единицы).
func blockOf(page int) int {
	if page < 1 {
		return 0
	}
	return (page - 1) / gridPerBlock
}

// pageGrid — клавиатура номеров страниц блока block (с нуля) из total страниц: номера идут рядами по gridRowButtons, текущая страница
// current выделена. page(n) — данные кнопки перехода на страницу n, blockData(b) — данные кнопки перехода к блоку b. Страниц больше
// gridPerBlock — снизу ряд из двух стрелок к соседним блокам; нет соседа — «■» (ничего не делает), ряд не меняет число кнопок.
func pageGrid(lang string, total, current, block int, page func(n int) string, blockData func(b int) string) [][]Button {
	total = max(total, 1)
	blocks := (total + gridPerBlock - 1) / gridPerBlock
	block = min(max(block, 0), blocks-1)
	first := block*gridPerBlock + 1
	last := min(first+gridPerBlock-1, total)
	var rows [][]Button
	var cur []Button
	for n := first; n <= last; n++ {
		b := Button{Text: strconv.Itoa(n), Data: page(n)}
		if n == current {
			b.Style = stylePrimary
		}
		cur = append(cur, b)
		if len(cur) == gridRowButtons {
			rows = append(rows, cur)
			cur = nil
		}
	}
	if len(cur) > 0 {
		rows = append(rows, cur)
	}
	if blocks > 1 {
		prev := Button{Text: pageNoArrow, Data: actNop}
		if block > 0 {
			from := (block-1)*gridPerBlock + 1
			prev = Button{Text: ":prev: " + strconv.Itoa(from) + "–" + strconv.Itoa(from+gridPerBlock-1), Data: blockData(block - 1)}
		}
		next := Button{Text: pageNoArrow, Data: actNop}
		if block < blocks-1 {
			from := (block+1)*gridPerBlock + 1
			to := min(from+gridPerBlock-1, total)
			next = Button{Text: ":next: " + strconv.Itoa(from) + "–" + strconv.Itoa(to), Data: blockData(block + 1)}
		}
		rows = append(rows, row(prev, next))
	}
	return rows
}

// gridTitle — подпись над клавиатурой номеров.
func gridTitle(lang string, current, total int) string {
	return i18n.T(lang, "diary.grid_pick", "page", current, "total", total)
}
