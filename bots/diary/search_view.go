package main

// ВРЕМЕННАЯ ЗАГЛУШКА ОТОБРАЖЕНИЯ (TEMPORARY): экран поиска по источникам собран без оформления, чтобы функция работала.
// Расположение и подписи кнопок, маркеры, формат строк результатов, сокращение названий и тексты придумывает и заменяет владелец проекта;
// логика (состояние, API, callback_data) от этого не зависит: этот файл — единственное место, которое меняется.
//
// Контракт данных слоя: на вход [searchScreen], на выход [View]. Чистая функция: ничего не читает и не отправляет.
// Поля, приходящие от API для каждого результата: source, external_id, display_name, names[], kind, year, episodes_total, age_rating,
// image_url, title_id, in_diary, can_add, can_add_reason, group_key; для страницы: status (ok, empty, unavailable, rate_limited),
// retryable, retry_after_secs, has_more, cached, attribution. Состояния экрана: результаты, пусто, источник недоступен, лимит,
// истёкший запрос ([searchExpiredView]), «уже в дневнике» (InDiary), «нельзя добавить» (CanAdd/CanAddReason), требование атрибуции.
// Уже сделано по указаниям владельца: источники — кнопки внутри сообщения, активный — цветом (primary); тайтл в дневнике — зелёным (success).

import (
	"strconv"
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// searchScreen — всё, что нужно экрану результатов поиска по источнику.
type searchScreen struct {
	Lang    string
	Query   string
	SID     string
	Sources []apiclient.SourceInfo
	Active  string // код активного источника
	Page    int
	Result  *apiclient.SourceSearchPage
}

func sourceName(sources []apiclient.SourceInfo, code string) string {
	for _, s := range sources {
		if s.Code == code {
			return s.Name
		}
	}
	return code
}

// sourceButtons — ряд источников; активный выделен цветом. Для одного источника выбирать не из чего, ряда нет.
func sourceButtons(sc searchScreen) []Button {
	if len(sc.Sources) < 2 {
		return nil
	}
	out := make([]Button, 0, len(sc.Sources))
	for _, s := range sc.Sources {
		b := Button{Text: s.Name, Data: cbData(actSourceSw, sc.SID, s.Code)}
		if s.Code == sc.Active {
			b.Style = stylePrimary
		}
		out = append(out, b)
	}
	return out
}

// hitLine — подпись кнопки результата: данные те же, что и в локальном поиске (название для показа, вид, год).
func hitLine(lang string, h apiclient.SourceHit) string {
	parts := []string{spa.Truncate(h.DisplayName, 40)}
	if k := kindLabel(lang, h.Kind); k != "" {
		parts = append(parts, k)
	}
	if h.Year != nil {
		parts = append(parts, strconv.Itoa(int(*h.Year)))
	}
	return strings.Join(parts, " · ")
}

// hitButton — кнопка результата. Тайтл уже в каталоге открывает обычную карточку, остальные — карточку источника.
func hitButton(lang string, h apiclient.SourceHit, back string) Button {
	var b Button
	if h.TitleId != nil {
		b = btn(hitLine(lang, h), actTitle, strconv.FormatInt(*h.TitleId, 10), back)
	} else {
		b = btn(hitLine(lang, h), actSourceItem, h.Source, h.ExternalId, back)
	}
	if h.InDiary != nil {
		b.Style = styleSuccess
	}
	return b
}

func attributionText(a *apiclient.Attribution) string {
	if a == nil || a.Text == nil {
		return ""
	}
	return strings.TrimSpace(*a.Text)
}

func searchScreenView(sc searchScreen) View {
	name := sourceName(sc.Sources, sc.Active)
	res := sc.Result
	var text string
	switch {
	case res == nil || res.Status == apiclient.Empty:
		text = i18n.T(sc.Lang, "diary.search_empty", "q", spa.Truncate(sc.Query, 60))
	case res.Status == apiclient.Unavailable:
		text = i18n.T(sc.Lang, "diary.source_unavailable", "source", name)
	case res.Status == apiclient.RateLimited:
		secs := int64(10)
		if res.RetryAfterSecs != nil {
			secs = *res.RetryAfterSecs
		}
		text = i18n.T(sc.Lang, "diary.source_rate_limited", "source", name, "secs", secs)
	default:
		text = i18n.T(sc.Lang, "diary.search_title_src", "q", spa.Truncate(sc.Query, 60), "source", name)
	}
	if res != nil {
		if a := attributionText(res.Attribution); a != "" {
			text += "\n\n" + a
		}
	}
	text = spa.FitText(text, maxText)

	v := View{Text: text, Rich: spa.RichFromText(text)}
	if srcs := sourceButtons(sc); len(srcs) > 0 {
		v.Inline = [][]Button{srcs}
		v.Rich += spa.RichButtons("center", srcs...)
	}
	if res != nil && res.Status == apiclient.Ok {
		back := backSearch(sc.Page)
		for _, h := range res.Items {
			v.Rows = append(v.Rows, row(hitButton(sc.Lang, h, back)))
		}
		if nav := pagerRow(sc.Lang, sc.Page, res.HasMore, func(n int) string { return cbData(actSearchPg, sc.SID, strconv.Itoa(n)) }); nav != nil {
			v.Rows = append(v.Rows, nav)
		}
	}
	if res != nil && (res.Status == apiclient.Unavailable || res.Status == apiclient.RateLimited) && res.Retryable {
		v.Rows = append(v.Rows, row(btn(i18n.T(sc.Lang, "diary.btn_retry"), actSearchPg, sc.SID, strconv.Itoa(sc.Page))))
	}
	if res != nil && res.Attribution != nil && res.Attribution.Url != nil && res.Attribution.Text != nil && *res.Attribution.Url != "" {
		v.Rows = append(v.Rows, row(Button{Text: *res.Attribution.Text, URL: *res.Attribution.Url}))
	}
	v.Rows = append(v.Rows, row(btn(i18n.T(sc.Lang, "diary.btn_search"), actSearchAsk), btn(i18n.T(sc.Lang, "diary.btn_menu"), actMenu)))
	return v
}

// searchExpiredView — состояние поиска истекло или экран устарел: просим повторить запрос.
func searchExpiredView(lang string) View {
	return View{
		Text: i18n.T(lang, "diary.search_stale"),
		Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_search"), actSearchAsk)), toMenu(lang)},
	}
}
