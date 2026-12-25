package main

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// Цвета кнопок Telegram: danger — красная (необратимое действие), primary — синяя (текущий выбор).
const (
	styleDanger  = "danger"
	stylePrimary = "primary"
	// success — зелёная: тайтл уже в дневнике (вместо галочки в тексте).
	styleSuccess = "success"
)

const (
	maxCaption = spa.MaxCaption
	maxText    = spa.MaxText
	perPage    = 8
	// listPerPage — сколько записей на странице списка дневника (таблица из двух колонок).
	listPerPage = 10
)

// Button и View — общие типы экранов (libs/go/spa): слой экранов чистый (данные → экран) и не знает про Telegram.
type (
	Button = spa.Button
	View   = spa.View
)

func btn(text, action string, args ...string) Button {
	return Button{Text: text, Data: cbData(action, args...)}
}

func row(b ...Button) []Button { return b }

func statusLabel(lang string, status apiclient.Status) string {
	return i18n.T(lang, "diary.status_"+string(status))
}

// statusIn — название статуса в разделе: у манги «Читаю» и «Прочитано».
func statusIn(lang string, media apiclient.MediaType, status apiclient.Status) string {
	return words(lang, media, "diary.status_"+string(status))
}

func kindLabel(lang string, kind *string) string {
	if kind == nil || *kind == "" {
		return ""
	}
	key := "diary.kind_" + *kind
	if l := i18n.T(lang, key); l != key {
		return l
	}
	return strings.ToUpper(*kind)
}

// progressBar — шкала из 10 делений и «14 / 24» (или «14 / ?», если число серий неизвестно).
func progressBar(progress int32, total *int32) string {
	const cells = 10
	filled := 0
	totalText := "?"
	if total != nil && *total > 0 {
		totalText = strconv.Itoa(int(*total))
		filled = int((int64(progress)*cells + int64(*total)/2) / int64(*total))
		if progress > 0 && filled == 0 {
			filled = 1
		}
		filled = min(filled, cells)
	}
	return strings.Repeat("▰", filled) + strings.Repeat("▱", cells-filled) + fmt.Sprintf(" %d / %s", progress, totalText)
}

func simpleView(text string, rows ...[]Button) View {
	return View{Text: spa.FitText(text, maxText), Rows: rows}
}

func helpView(lang string) View {
	return simpleView(i18n.T(lang, "diary.help"))
}

// humanTime — «3 д 5 ч», «4 ч 20 мин» или «35 мин».
func humanTime(lang string, minutes int64) string {
	switch {
	case minutes >= 24*60:
		return i18n.T(lang, "diary.time_dh", "days", minutes/(24*60), "hours", (minutes%(24*60))/60)
	case minutes >= 60:
		return i18n.T(lang, "diary.time_h", "hours", minutes/60, "minutes", minutes%60)
	}
	return i18n.T(lang, "diary.time_m", "minutes", minutes)
}

func derefStr(s *string) string {
	if s == nil {
		return ""
	}
	return *s
}
