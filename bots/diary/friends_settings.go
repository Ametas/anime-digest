package main

// Общие настройки показа друзьям: что я показываю всем друзьям по умолчанию и принимаю ли рекомендации. Личная настройка для конкретного
// друга (экран друга) выше общей; правило «что действует» живёт в API, здесь только экран и кнопки.

import (
	"context"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// toggleIcon — шорткод эмодзи выключателя.
func toggleIcon(on bool) string {
	if on {
		return ":toggle_on:"
	}
	return ":toggle_off:"
}

// levelRow — четыре кнопки уровня; выбранный подсвечивается цветом (не значком), данные кнопки при этом нейтральны. selected "" — не выбран ни один.
func levelRow(lang string, selected apiclient.Level, mark bool, data func(code string) string) []Button {
	var out []Button
	for _, c := range []string{"n", "l", "r", "h"} {
		l := levelCodes[c]
		b := Button{Text: levelShort(lang, l), Data: data(c)}
		if mark && l == selected {
			b.Style = styleSuccess
			b.Data = actNop
		}
		out = append(out, b)
	}
	return out
}

// friendsSettingsView — экран общих настроек: таблица «что сейчас», уровни по умолчанию, приём рекомендаций.
func friendsSettingsView(lang string, st *apiclient.FriendSettings) View {
	t := kvTable{Head: i18n.T(lang, "diary.fset_head")}
	t.Add(i18n.T(lang, "diary.fset_row_level"), levelText(lang, st.DefaultLevel))
	t.Add(i18n.T(lang, "diary.fset_row_shares"), toggleIcon(st.AcceptShares))
	note := i18n.T(lang, "diary.fset_note")
	accept := btn(toggleIcon(st.AcceptShares)+" "+i18n.T(lang, "diary.btn_fset_accept"), actFriendsAccept, "1")
	if st.AcceptShares {
		accept.Data = cbData(actFriendsAccept, "0")
		accept.Style = styleSuccess
	}
	v := simpleView(t.Text()+"\n\n"+note,
		levelRow(lang, st.DefaultLevel, true, func(c string) string { return cbData(actFriendsLevel, c) }),
		row(accept),
	)
	v.Rich = t.Rich() + spa.RichParagraph(note)
	return v
}

func (b *Bot) showFriendsSettings(ctx context.Context, s *botmw.Session, cur msgRef) {
	st, err := b.api.FriendSettings(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, friendsSettingsView(s.Lang, st))
}

// saveFriendsSettings читает текущие настройки, меняет одно поле и записывает: имя для друзей и остальное API требует целиком.
func (b *Bot) saveFriendsSettings(ctx context.Context, s *botmw.Session, cur msgRef, change func(st *apiclient.FriendSettings) *apiclient.Level) {
	st, err := b.api.FriendSettings(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	level := change(st)
	st, err = b.api.FriendSettingsPut(ctx, st.Alias, st.AcceptShares, level)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, friendsSettingsView(s.Lang, st))
}

// routeFriendsSettings выполняет кнопки общих настроек.
func (b *Bot) routeFriendsSettings(ctx context.Context, s *botmw.Session, cur msgRef, cb callback) string {
	switch cb.Action {
	case actFriendsSet:
		b.showFriendsSettings(ctx, s, cur)
	case actFriendsLevel:
		level, known := levelCodes[cb.Arg(0)]
		if !known {
			return staleToast(s)
		}
		b.saveFriendsSettings(ctx, s, cur, func(*apiclient.FriendSettings) *apiclient.Level { return &level })
	case actFriendsAccept:
		if v := cb.Arg(0); v != "0" && v != "1" {
			return staleToast(s)
		}
		on := cb.Arg(0) == "1"
		b.saveFriendsSettings(ctx, s, cur, func(st *apiclient.FriendSettings) *apiclient.Level {
			st.AcceptShares = on
			return nil
		})
	}
	return ""
}
