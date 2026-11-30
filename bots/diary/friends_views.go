package main

import (
	"fmt"
	"strconv"
	"strings"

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
	rows = append(rows, toMenu(lang))
	return simpleView(text, rows...)
}

func friendView(lang string, f *apiclient.FriendItem) View {
	link := strconv.FormatInt(f.LinkId, 10)
	accept := i18n.T(lang, "diary.off")
	acceptTarget := "1"
	if f.AcceptShares {
		accept, acceptTarget = i18n.T(lang, "diary.on"), "0"
	}
	text := i18n.T(lang, "diary.friend_title", "name", spa.Truncate(f.Name, 40),
		"mine", levelText(lang, f.IShow), "theirs", levelText(lang, f.TheyShow), "accept", accept)
	var levels []Button
	for _, c := range []string{"n", "l", "r", "h"} {
		l := levelCodes[c]
		b := btn(levelShort(lang, l), actFriendLevel, link, c)
		if l == f.IShow {
			b.Text = "● " + b.Text
			b.Data = actNop
		}
		levels = append(levels, b)
	}
	acceptBtn := btn(i18n.T(lang, "diary.btn_friend_accept_toggle", "state", accept), actFriendAccept, link, acceptTarget)
	return simpleView(text,
		row(btn(i18n.T(lang, "diary.btn_friend_diary"), actFriendDiary, link)),
		levels,
		row(acceptBtn),
		row(btn(i18n.T(lang, "diary.btn_friend_remove"), actFriendDelAsk, link), btn(i18n.T(lang, "diary.btn_friend_block"), actFriendBlkAsk, link)),
		row(btn(i18n.T(lang, "diary.btn_friends_back"), actFriends), toMenu(lang)[0]),
	)
}

func friendDiaryView(lang, name, link string, d *apiclient.FriendDiary) View {
	back := row(btn(i18n.T(lang, "diary.btn_back"), actFriendOpen, link))
	if d.Access == apiclient.None {
		return simpleView(i18n.T(lang, "diary.friend_diary_closed"), back)
	}
	text := i18n.T(lang, "diary.friend_diary_head", "name", spa.Truncate(name, 40))
	if len(d.Items) == 0 {
		return simpleView(text+"\n\n"+i18n.T(lang, "diary.friend_diary_empty"), back)
	}
	var lines []string
	for _, e := range d.Items {
		rating := ""
		if e.Rating != nil {
			rating = i18n.T(lang, "diary.friend_rating", "rating", *e.Rating)
		}
		lines = append(lines, i18n.T(lang, "diary.friend_line", "title", spa.Truncate(e.Title.Name, 50),
			"status", statusLabel(lang, e.Status), "progress", e.Progress, "rating", rating))
	}
	return simpleView(text+"\n\n"+strings.Join(lines, "\n"), back)
}

func sharesView(lang string, items []apiclient.IncomingShare) View {
	if len(items) == 0 {
		return simpleView(i18n.T(lang, "diary.shares_empty"), row(btn(i18n.T(lang, "diary.btn_friends_back"), actFriends)), toMenu(lang))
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
	rows = append(rows, row(btn(i18n.T(lang, "diary.btn_friends_back"), actFriends)), toMenu(lang))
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
