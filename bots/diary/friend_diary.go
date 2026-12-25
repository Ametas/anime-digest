package main

import (
	"context"
	"strconv"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// showFriendDiary — дневник друга тем же экраном, что и мой (`renderList`): вкладки статусов, таблица, страницы. Что показать, решает API
// по уровню, который выдал друг; ниже уровня «список» экран пишет, что друг пока ничего не показывает.
func (b *Bot) showFriendDiary(ctx context.Context, s *botmw.Session, cur msgRef, link int64, code string, page int) {
	media, name, ok := listCode(code)
	if !ok {
		code = "a"
	}
	if page < 1 {
		page = 1
	}
	f, err := b.api.Friend(ctx, link)
	if err != nil {
		b.friendFail(ctx, s, cur, err)
		return
	}
	var status *apiclient.Status
	if name != "" {
		st := apiclient.Status(name)
		status = &st
	}
	viewKey := "fd." + strconv.FormatInt(link, 10) + "." + code
	cursor := ""
	if page > 1 {
		c, ok, _ := b.store.Cursor(ctx, s.TelegramID, viewKey, page)
		if !ok {
			page = 1 // курсор протух: начинаем с первой страницы
		}
		cursor = c
	}
	d, err := b.api.FriendDiary(ctx, link, media, status, cursor, listPerPage)
	if err != nil {
		b.friendFail(ctx, s, cur, err)
		return
	}
	if d.NextCursor != nil {
		_ = b.store.SetCursor(ctx, s.TelegramID, viewKey, page+1, *d.NextCursor)
	}
	b.render(ctx, s, cur, friendDiaryView(s.Lang, f.Name, link, code, page, d, b.mangaOn(ctx)))
}

// friendDiaryView переиспользует `renderList`: записи друга превращаются в записи списка, счётчики — в сводку для вкладок.
func friendDiaryView(lang, name string, link int64, code string, page int, d *apiclient.FriendDiary, sections bool) View {
	if d.Access == apiclient.LevelNone {
		return simpleView(i18n.T(lang, "diary.friend_diary_closed"))
	}
	items := make([]listItem, 0, len(d.Items))
	for _, e := range d.Items {
		entry := apiclient.Entry{Title: e.Title, Status: e.Status, Progress: e.Progress, ProgressVolumes: e.ProgressVolumes, Rating: e.Rating}
		items = append(items, listItem{Entry: &entry})
	}
	sum := &apiclient.Summary{Counts: d.Counts, Total: d.Counts.Planned + d.Counts.Watching + d.Counts.Completed + d.Counts.OnHold + d.Counts.Dropped}
	media, status, _ := listCode(code)
	return renderList(lang, status, "r", page, items, d.NextCursor != nil, sum, listExtra{Friend: &friendList{Link: link, Name: name}, Media: media, Sections: sections})
}
