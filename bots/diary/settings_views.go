package main

import (
	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// settingsView — настройки модуля: таблица «параметр — состояние», кнопки-выключатели (по две в ряд; включённый зелёный, эмодзи состояния в подписи),
// выбор источника данных и ссылка на общие настройки в боте-хабе. Данные кнопки несут целевое значение флага.
func settingsView(lang string, st *apiclient.DiarySettings, hubURL string, sources []apiclient.SourceInfo) View {
	flag := func(key string, on bool) Button {
		return toggleButton(i18n.T(lang, "diary.btn_set_"+key), on, cbData(actSetFlag, key, "1"), cbData(actSetFlag, key, "0"))
	}
	t := kvTable{Head: i18n.T(lang, "diary.settings_title")}
	t.Add(i18n.T(lang, "diary.settings_row_public"), toggleIcon(st.ListPublic))
	t.Add(i18n.T(lang, "diary.settings_row_notify"), toggleIcon(st.NotifyNewEpisodes))
	t.Add(i18n.T(lang, "diary.settings_row_group"), toggleIcon(st.GroupFranchises))
	t.Add(i18n.T(lang, "diary.settings_row_main"), toggleIcon(st.MainStoryOnly))
	rows := [][]Button{
		row(flag("p", st.ListPublic), flag("n", st.NotifyNewEpisodes)),
		row(flag("g", st.GroupFranchises), flag("m", st.MainStoryOnly)),
	}
	if len(sources) > 1 {
		preferred := i18n.T(lang, "diary.pref_default")
		if st.PreferredSource != nil && *st.PreferredSource != "" {
			preferred = sourceName(sources, *st.PreferredSource)
		}
		t.Add(i18n.T(lang, "diary.settings_row_source"), preferred)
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
	note := i18n.T(lang, "diary.settings_note") + "\n" + i18n.T(lang, "diary.settings_general")
	v := simpleView(t.Text()+"\n\n"+note, rows...)
	v.Rich = t.Rich() + spa.RichParagraph(note)
	return v
}
