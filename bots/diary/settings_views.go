package main

import (
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// settingsView — флаги модуля и ссылка на общие настройки в боте-хабе. Кнопки несут целевое значение флага.
func settingsView(lang string, st *apiclient.DiarySettings, hubURL string, sources []apiclient.SourceInfo) View {
	state := func(on bool) string {
		if on {
			return i18n.T(lang, "diary.on")
		}
		return i18n.T(lang, "diary.off")
	}
	b2i := func(on bool) string {
		if on {
			return "1"
		}
		return "0"
	}
	pubKey, notifyKey := "diary.btn_public_on", "diary.btn_notify_on"
	if st.ListPublic {
		pubKey = "diary.btn_public_off"
	}
	if st.NotifyNewEpisodes {
		notifyKey = "diary.btn_notify_off"
	}
	mainKey := "diary.btn_main_set_on"
	if st.MainStoryOnly {
		mainKey = "diary.btn_main_set_off"
	}
	groupKey := "diary.btn_group_on"
	if st.GroupFranchises {
		groupKey = "diary.btn_group_off"
	}
	preferred := i18n.T(lang, "diary.pref_default")
	if st.PreferredSource != nil && *st.PreferredSource != "" {
		preferred = sourceName(sources, *st.PreferredSource)
	}
	lines := []string{
		i18n.T(lang, "diary.settings_title"), "",
		i18n.T(lang, "diary.settings_public", "state", state(st.ListPublic)),
		i18n.T(lang, "diary.settings_notify", "state", state(st.NotifyNewEpisodes)),
		i18n.T(lang, "diary.settings_group", "state", state(st.GroupFranchises)),
		i18n.T(lang, "diary.settings_main", "state", state(st.MainStoryOnly)),
	}
	if len(sources) > 1 {
		lines = append(lines, i18n.T(lang, "diary.settings_source", "source", preferred))
	}
	text := strings.Join(append(lines, "", i18n.T(lang, "diary.settings_note"), i18n.T(lang, "diary.settings_general")), "\n")
	rows := [][]Button{
		row(btn(i18n.T(lang, pubKey), actSetFlag, "p", b2i(!st.ListPublic))),
		row(btn(i18n.T(lang, notifyKey), actSetFlag, "n", b2i(!st.NotifyNewEpisodes))),
		row(btn(i18n.T(lang, groupKey), actSetFlag, "g", b2i(!st.GroupFranchises))),
		row(btn(i18n.T(lang, mainKey), actSetFlag, "m", b2i(!st.MainStoryOnly))),
	}
	if len(sources) > 1 {
		// выбор источника данных: активный подсвечен цветом, «по умолчанию» возвращает общий приоритет каталога
		var picks []Button
		def := btn(i18n.T(lang, "diary.pref_default"), actPrefSource, "-")
		if st.PreferredSource == nil || *st.PreferredSource == "" {
			def.Style = stylePrimary
		}
		picks = append(picks, def)
		for _, src := range sources {
			b := btn(src.Name, actPrefSource, src.Code)
			if st.PreferredSource != nil && *st.PreferredSource == src.Code {
				b.Style = stylePrimary
			}
			picks = append(picks, b)
		}
		rows = append(rows, picks)
	}
	if hubURL != "" {
		rows = append(rows, row(Button{Text: i18n.T(lang, "diary.btn_hub_settings"), URL: hubURL}))
	}
	rows = append(rows, toMenu(lang))
	return View{Text: spa.FitText(text, maxText), Rows: rows}
}
