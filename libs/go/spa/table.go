package spa

import (
	"strings"
	"unicode"
)

// Cell — ячейка таблицы: текст, сколько базовых колонок она занимает и сколько строк разрешено (0 — сколько понадобится).
type Cell struct {
	Text     string
	Span     int // 0 и 1 — одна колонка
	MaxLines int
}

// C — короткая запись ячейки в одну колонку.
func C(text string) Cell { return Cell{Text: text} }

// DisplayWidth — ширина строки в знакоместах моноширинного шрифта: CJK и эмодзи занимают два, комбинируемые знаки — ни одного.
func DisplayWidth(s string) int {
	n := 0
	for _, r := range s {
		n += runeWidth(r)
	}
	return n
}

func runeWidth(r rune) int {
	switch {
	case r == 0x200B || r == 0x200D || r == 0xFE0F || unicode.Is(unicode.Mn, r):
		return 0
	case r >= 0x1100 && r <= 0x115F, r >= 0x2E80 && r <= 0xA4CF, r >= 0xAC00 && r <= 0xD7A3, r >= 0xF900 && r <= 0xFAFF,
		r >= 0xFE30 && r <= 0xFE6F, r >= 0xFF00 && r <= 0xFF60, r >= 0xFFE0 && r <= 0xFFE6,
		r >= 0x1F300 && r <= 0x1F64F, r >= 0x1F900 && r <= 0x1F9FF:
		return 2
	}
	return 1
}

func padRight(s string, width int) string {
	if w := DisplayWidth(s); w < width {
		return s + strings.Repeat(" ", width-w)
	}
	return s
}

// wrap разбивает текст на строки не шире width: сначала по явным переводам строки, затем по словам; слишком длинное слово
// режется по знакоместам. При maxLines > 0 лишнее заменяется многоточием на последней строке.
func wrap(text string, width, maxLines int) []string {
	var lines []string
	for _, para := range strings.Split(text, "\n") {
		lines = append(lines, wrapParagraph(para, width)...)
	}
	if len(lines) == 0 {
		lines = []string{""}
	}
	if maxLines > 0 && len(lines) > maxLines {
		lines = lines[:maxLines]
		last := []rune(lines[maxLines-1])
		for DisplayWidth(string(last))+1 > width && len(last) > 0 {
			last = last[:len(last)-1]
		}
		lines[maxLines-1] = strings.TrimRight(string(last), " ") + "…"
	}
	return lines
}

func wrapParagraph(text string, width int) []string {
	var lines []string
	cur, curW := "", 0
	flush := func() {
		if cur != "" {
			lines = append(lines, cur)
		}
		cur, curW = "", 0
	}
	for _, word := range strings.Fields(text) {
		for DisplayWidth(word) > width {
			if curW > 0 {
				flush()
			}
			var head []rune
			w := 0
			rs := []rune(word)
			i := 0
			for ; i < len(rs); i++ {
				rw := runeWidth(rs[i])
				if w+rw > width {
					break
				}
				head = append(head, rs[i])
				w += rw
			}
			if len(head) == 0 { // ширина меньше одного знака: не зацикливаемся
				head, i = rs[:1], 1
			}
			lines = append(lines, string(head))
			word = string(rs[i:])
		}
		switch {
		case word == "":
		case curW == 0:
			cur, curW = word, DisplayWidth(word)
		case curW+1+DisplayWidth(word) <= width:
			cur += " " + word
			curW += 1 + DisplayWidth(word)
		default:
			flush()
			cur, curW = word, DisplayWidth(word)
		}
	}
	flush()
	if len(lines) == 0 {
		lines = []string{""}
	}
	return lines
}

// Table рисует таблицу рамкой из символов псевдографики для вставки в блок кода. cols — ширины базовых колонок (текст без отступов);
// каждая строка — набор ячеек, суммарно занимающих все колонки (Cell.Span). Строки одной таблицы выравниваются по общей сетке,
// а на стыках рамки сами выбираются нужные символы (┬ ┴ ┼). Текст ячеек переносится по словам.
func Table(cols []int, rows ...[]Cell) string {
	if len(cols) == 0 || len(rows) == 0 {
		return ""
	}
	// Позиции разделителей строки и её ячейки с готовыми строками.
	type laid struct {
		bars  []int      // знакоместа вертикальных разделителей внутри строки
		cells [][]string // строки каждой ячейки, дополненные пробелами до ширины
		h     int
	}
	total := 1
	for _, w := range cols {
		total += w + 3
	}
	var out []laid
	for _, r := range rows {
		var l laid
		col, x := 0, 0
		for _, c := range r {
			span := max(c.Span, 1)
			if col+span > len(cols) {
				span = len(cols) - col
			}
			w := 0
			for i := col; i < col+span; i++ {
				w += cols[i]
			}
			w += 3 * (span - 1)
			lines := wrap(c.Text, w, c.MaxLines)
			for i := range lines {
				lines[i] = padRight(lines[i], w)
			}
			l.cells = append(l.cells, lines)
			l.h = max(l.h, len(lines))
			x += w + 3
			col += span
			if col < len(cols) {
				l.bars = append(l.bars, x)
			}
		}
		out = append(out, l)
	}

	hasBar := func(l *laid, x int) bool {
		if l == nil {
			return false
		}
		for _, b := range l.bars {
			if b == x {
				return true
			}
		}
		return false
	}
	// border — горизонтальная линия между строками above и below (nil — верх или низ таблицы).
	border := func(above, below *laid) string {
		var b strings.Builder
		// x — номер знакоместа в линии шириной total: 0 — левый край, total-1 — правый.
		for x := 0; x < total; x++ {
			var up, down bool
			switch {
			case x == 0 || x == total-1:
				up, down = above != nil, below != nil
			default:
				up, down = hasBar(above, x), hasBar(below, x)
			}
			switch {
			case x == 0:
				b.WriteString(pick(up, down, "└", "┌", "├", "─"))
			case x == total-1:
				b.WriteString(pick(up, down, "┘", "┐", "┤", "─"))
			default:
				b.WriteString(pick(up, down, "┴", "┬", "┼", "─"))
			}
		}
		return b.String()
	}

	var lines []string
	for i := range out {
		var above *laid
		if i > 0 {
			above = &out[i-1]
		}
		lines = append(lines, border(above, &out[i]))
		l := &out[i]
		for y := 0; y < l.h; y++ {
			var b strings.Builder
			b.WriteString("│ ")
			for ci, cell := range l.cells {
				if ci > 0 {
					b.WriteString(" │ ")
				}
				if y < len(cell) {
					b.WriteString(cell[y])
				} else {
					b.WriteString(strings.Repeat(" ", DisplayWidth(cell[0])))
				}
			}
			b.WriteString(" │")
			lines = append(lines, b.String())
		}
	}
	lines = append(lines, border(&out[len(out)-1], nil))
	return strings.Join(lines, "\n")
}

// pick выбирает символ рамки: both — линия идёт и вверх, и вниз; только верх; только низ; ни туда ни туда.
func pick(up, down bool, upOnly, downOnly, both, none string) string {
	switch {
	case up && down:
		return both
	case up:
		return upOnly
	case down:
		return downOnly
	}
	return none
}
