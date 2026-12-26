package main

import (
	"context"
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

// Миниапп включён: в карточке и в меню есть кнопка, которая открывает нужный экран; выключен — кнопки нет.
func TestTheCardAndTheMenuLeadToTheMiniApp(t *testing.T) {
	has := func(v View, url string) bool {
		for _, r := range v.Rows {
			for _, b := range r {
				if url != "" && b.URL == url || url == "" && strings.Contains(b.URL, "startapp") {
					return true
				}
			}
		}
		return false
	}
	c := cardData{ID: 5, Name: "Т"}
	if has(cardView("ru", c, "", cardOpts{}), "") {
		t.Error("миниапп выключен, а кнопка есть")
	}
	c.AppURL = "https://t.me/hub?startapp=anime-5_bot-diary"
	for _, in := range []bool{false, true} {
		c.InDiary, c.Status = in, apiclient.Watching
		if !has(cardView("ru", c, "", cardOpts{}), c.AppURL) {
			t.Errorf("нет кнопки миниаппа (в дневнике: %v)", in)
		}
	}
}

// Уведомление и приглашение ведут в миниапп; номер уведомления едет в ссылке, чтобы не прислать лишнее напоминание.
func TestNoticesAndInvitesLeadToTheMiniApp(t *testing.T) {
	b := newTestBot()
	ctx := context.Background()
	notice := reminderView(notifyData{DeliveryID: 17, TitleID: 5, Name: "Т"})
	if v := b.withApp(ctx, "ru", notice, 5, 17); len(v.Rows) != len(notice.Rows) {
		t.Errorf("миниапп выключен, а кнопка появилась: %+v", v.Rows)
	}
	url, app := "https://t.me/hub", "https://t.me/hub?startapp"
	b = newTestBot()
	b.api.bots = []apiclient.BotInfo{{Code: "hub", Url: &url, AppUrl: &app}}
	v := b.withApp(ctx, "ru", notice, 5, 17)
	if len(v.Rows) != len(notice.Rows)+1 || v.Rows[0][0].URL != app+"=anime-5_bot-diary_d17" {
		t.Errorf("кнопка миниаппа первой: %+v", v.Rows)
	}
	if got := b.inviteLink(ctx, "abcdefgh234567ab"); got != app+"=friends_bot-diary_inv-abcdefgh234567ab" {
		t.Errorf("приглашение: %q", got)
	}
}
