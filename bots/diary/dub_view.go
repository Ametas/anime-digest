package main

// ВРЕМЕННАЯ ЗАГЛУШКА ОТОБРАЖЕНИЯ (TEMPORARY): экраны подписки на русскую озвучку собраны без оформления. Расположение и подписи кнопок,
// тексты и вид уведомления придумывает и заменяет владелец проекта; логика (API, состояние, события) от этого не зависит.
// Контракт данных: кнопка переключателя получает `dub_subscription_available` и `dub_subscribed` (из карточки), список — `DubSubscriptions`
// (подписки, предел, остаток), уведомление — данные события `diary.dub_released` (название, номер серии, id тайтла).

import (
	"fmt"
	"strconv"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// dubButton — переключатель подписки: несёт целевое значение (подписаться или отписаться), поэтому двойной тап безопасен.
func dubButton(lang, id string, subscribed bool, back string) Button {
	if subscribed {
		return btn(i18n.T(lang, "diary.btn_dub_off"), actDubSet, id, "0", back)
	}
	return btn(i18n.T(lang, "diary.btn_dub_on"), actDubSet, id, "1", back)
}

// appendDub добавляет кнопку подписки, только если у тайтла есть озвучка: предлагать подписку на то, чего нет, нельзя.
func appendDub(lang string, rows [][]Button, c cardData, id, back string) [][]Button {
	if !c.DubAvailable {
		return rows
	}
	return append(rows, row(dubButton(lang, id, c.DubSubscribed, back)))
}

func dubListView(lang string, l *apiclient.DubSubscriptions) View {
	limit := ""
	if l.Limit != nil {
		limit = fmt.Sprintf(" (%d / %d)", l.Used, *l.Limit)
	}
	text := i18n.T(lang, "diary.dub_list_title", "limit", limit)
	v := View{}
	if len(l.Items) == 0 {
		text += "\n\n" + i18n.T(lang, "diary.dub_list_empty")
	}
	v.Text = spa.FitText(text, maxText)
	for _, it := range l.Items {
		v.Rows = append(v.Rows, row(btn(spa.Truncate(it.Title.Name, 40), actTitle, strconv.FormatInt(it.Title.Id, 10), "d")))
	}
	v.Rows = append(v.Rows, toMenu(lang))
	return v
}

func dubOffView(lang string) View {
	return View{Text: i18n.T(lang, "diary.dub_off"), Rows: [][]Button{toMenu(lang)}}
}

// dubEpisode — номер серии без лишнего «.0».
func dubEpisode(n float64) string {
	if n == float64(int64(n)) {
		return strconv.FormatInt(int64(n), 10)
	}
	return strconv.FormatFloat(n, 'f', -1, 64)
}

// dubReleasedView — уведомление о выходе серии. Потоковых ссылок и торрентов нет: только название, серия и переход к тайтлу в боте.
func dubReleasedView(lang, name string, episode float64, titleID int64) View {
	return View{
		Text: i18n.T(lang, "diary.dub_released", "name", spa.Truncate(name, 80), "episode", dubEpisode(episode)),
		Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_open_title"), actTitle, strconv.FormatInt(titleID, 10), "m"))},
	}
}
