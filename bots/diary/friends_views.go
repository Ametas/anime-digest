package main

import (
	"fmt"
	"strconv"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

func levelText(lang string, l apiclient.Level) string { return i18n.T(lang, "diary.level_"+string(l)) }

func levelShort(lang string, l apiclient.Level) string {
	return i18n.T(lang, "diary.level_short_"+string(l))
}

func friendsView(lang string, l *apiclient.FriendList, shares int) View {
	limit := ""
	if l.Limit != nil {
		limit = i18n.T(lang, "diary.friends_limit", "limit", *l.Limit)
	}
	text := i18n.T(lang, "diary.friends_title", "used", l.Used, "limit", limit)
	if len(l.Items) == 0 {
		text += "\n\n" + i18n.T(lang, "diary.friends_empty")
	}
	var rows [][]Button
	for _, f := range l.Items {
		name := spa.Truncate(f.Name, 40)
		rows = append(rows, row(btn(name, actFriendOpen, strconv.FormatInt(f.LinkId, 10))))
	}
	rows = append(rows, row(btn(i18n.T(lang, "diary.btn_friend_invite"), actInviteNew)))
	rows = append(rows, row(btn(i18n.T(lang, "diary.btn_friend_shares", "n", shares), actShares)))
	return simpleView(text, rows...)
}

// friendView — экран друга: таблица «что видно кому» (у каждой строки свой эмодзи), под ней дневник, уровень видимости (выбранный подсвечен цветом),
// приём рекомендаций и опасные действия (красные).
func friendView(lang string, f *apiclient.FriendItem) View {
	link := strconv.FormatInt(f.LinkId, 10)
	name := spa.Truncate(f.Name, 40)
	toggle := func(on bool) string {
		if on {
			return ":toggle_on:"
		}
		return ":toggle_off:"
	}
	text := i18n.T(lang, "diary.friend_title", "name", name,
		"mine", levelText(lang, f.IShow), "theirs", levelText(lang, f.TheyShow), "accept", toggle(f.AcceptShares))
	rich := spa.RichTable(
		[]spa.RichCell{{Text: ":friend: " + name, Colspan: 2, Header: true, Align: "left"}},
		[]spa.RichCell{{Text: i18n.T(lang, "diary.friend_row_mine"), Align: "left"}, {Text: levelText(lang, f.IShow), Align: "left"}},
		[]spa.RichCell{{Text: i18n.T(lang, "diary.friend_row_theirs"), Align: "left"}, {Text: levelText(lang, f.TheyShow), Align: "left"}},
		[]spa.RichCell{{Text: i18n.T(lang, "diary.friend_row_shares"), Align: "left"}, {Text: toggle(f.AcceptShares), Align: "left"}},
	)
	var levels []Button
	for _, c := range []string{"n", "l", "r", "h"} {
		l := levelCodes[c]
		b := btn(levelShort(lang, l), actFriendLevel, link, c)
		if l == f.IShow {
			b.Style = styleSuccess // выбранный уровень — цветом кнопки, не значком в подписи
			b.Data = actNop
		}
		levels = append(levels, b)
	}
	acceptBtn := btn(toggle(f.AcceptShares)+" "+i18n.T(lang, "diary.btn_friend_accept_toggle"), actFriendAccept, link, "1")
	if f.AcceptShares {
		acceptBtn.Data = cbData(actFriendAccept, link, "0")
		acceptBtn.Style = styleSuccess
	}
	remove := btn(i18n.T(lang, "diary.btn_friend_remove"), actFriendDelAsk, link)
	block := btn(i18n.T(lang, "diary.btn_friend_block"), actFriendBlkAsk, link)
	remove.Style, block.Style = styleDanger, styleDanger
	v := simpleView(text,
		row(btn(i18n.T(lang, "diary.btn_friend_diary"), actFriendDiary, link, "a", "1")),
		levels,
		row(acceptBtn),
		row(remove, block),
	)
	v.Rich = rich
	return v
}

func sharesView(lang string, items []apiclient.IncomingShare) View {
	if len(items) == 0 {
		return simpleView(i18n.T(lang, "diary.shares_empty"))
	}
	text := i18n.T(lang, "diary.shares_title")
	var rows [][]Button
	for i, s := range items {
		if i == 5 { // экран-заглушка: остальные покажутся после разбора первых
			break
		}
		id := strconv.FormatInt(s.Id, 10)
		text += "\n\n" + i18n.T(lang, "diary.share_line", "from", spa.Truncate(s.FromName, 30), "title", spa.Truncate(s.Title.Name, 60))
		rows = append(rows, row(btn(fmt.Sprintf("%d. %s", i+1, i18n.T(lang, "diary.btn_share_accept")), actShareAccept, id),
			btn(i18n.T(lang, "diary.btn_share_decline"), actShareDecline, id)))
	}
	return simpleView(text, rows...)
}

func friendConfirmView(lang, text, yes string, back Button) View {
	return simpleView(text, row(btn(i18n.T(lang, "diary.btn_friend_yes"), yes), back))
}

func friendNoticeView(n friendNotice) View {
	lang := n.Lang
	if lang == "" {
		lang = "ru"
	}
	friend := spa.Truncate(n.Friend, 40)
	if n.Kind == "share_received" {
		return View{
			Text: i18n.T(lang, "diary.notice_share", "friend", friend, "title", spa.Truncate(n.Title, 80)),
			Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_notice_open"), actShares))},
		}
	}
	return View{
		Text: i18n.T(lang, "diary.notice_invite", "friend", friend),
		Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_friends"), actFriends))},
	}
}
