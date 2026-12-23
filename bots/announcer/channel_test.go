package main

import (
	"encoding/json"
	"fmt"
	"net/http"
	"slices"
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/go-telegram/bot/models"
)

func ids(p *[]int32) []int32 {
	if p == nil {
		return nil
	}
	return *p
}

// Удалённым считаем пост только по прямому ответу Telegram; незнакомая ошибка и лимит ничего не удаляют.
func TestChannelSyncReportsOnlyMissingPosts(t *testing.T) {
	var reports []apiclient.ChannelSync
	d, tg := editorialPair(t, func(w http.ResponseWriter, r *http.Request) {
		var q apiclient.ChannelSync
		if json.NewDecoder(r.Body).Decode(&q) != nil || r.URL.Path != "/v1/channel/posts" || q.Channel != -8 {
			t.Error("wrong request")
		}
		w.Header().Set("Content-Type", "application/json")
		if q.Claim != nil && *q.Claim {
			fmt.Fprint(w, `{"check":[1,2,3,4,5],"remove":[{"message_id":10,"poll_id":11},{"message_id":12},{"message_id":13}]}`)
			return
		}
		reports = append(reports, q)
		fmt.Fprint(w, `{"check":[],"remove":[]}`)
	}, func(w http.ResponseWriter, r *http.Request) {
		if r.FormValue("chat_id") != "-8" || r.FormValue("reply_markup") != "" {
			t.Error("wrong message")
		}
		bad := func(text string) {
			fmt.Fprintf(w, `{"ok":false,"error_code":400,"description":"Bad Request: %s"}`, text)
		}
		switch id := r.FormValue("message_id"); {
		case strings.HasSuffix(r.URL.Path, "/deleteMessage") && id == "12":
			bad("message can't be deleted")
		case strings.HasSuffix(r.URL.Path, "/deleteMessage") && id == "13":
			bad("message to delete not found")
		case strings.HasSuffix(r.URL.Path, "/deleteMessage"):
			fmt.Fprint(w, `{"ok":true,"result":true}`)
		case id == "1":
			bad("message is not modified")
		case id == "2":
			bad("message to edit not found")
		case id == "3":
			bad("chat not found")
		case id == "4":
			fmt.Fprint(w, `{"ok":false,"error_code":429,"description":"Too Many Requests","parameters":{"retry_after":5}}`)
		default:
			t.Error("checked after the limit")
		}
	})
	if err := d.syncChannel(t.Context(), tg); err == nil {
		t.Fatal("limit must be reported")
	}
	if len(reports) != 1 || !slices.Equal(ids(reports[0].Gone), []int32{10, 13, 2}) || !slices.Equal(ids(reports[0].Refused), []int32{12}) {
		t.Fatalf("unexpected report %+v", reports)
	}
}

func TestChannelPostOfAPersonIsRemembered(t *testing.T) {
	var seen []apiclient.ChannelSeen
	d, tg := editorialPair(t, func(w http.ResponseWriter, r *http.Request) {
		var q apiclient.ChannelSync
		_ = json.NewDecoder(r.Body).Decode(&q)
		seen = append(seen, *q.Seen...)
		w.Header().Set("Content-Type", "application/json")
		fmt.Fprint(w, `{"check":[],"remove":[]}`)
	}, func(http.ResponseWriter, *http.Request) { t.Error("unexpected call") })
	post := &models.Message{ID: 5, Date: 1, Chat: models.Chat{ID: -8}, Text: "Привет"}
	d.channelPost(t.Context(), tg, &models.Update{ChannelPost: post})
	d.channelPost(t.Context(), tg, &models.Update{EditedChannelPost: &models.Message{ID: 6, Chat: models.Chat{ID: -8}, Caption: "Фото", ReplyMarkup: &models.InlineKeyboardMarkup{}}})
	d.channelPost(t.Context(), tg, &models.Update{ChannelPost: &models.Message{ID: 7, Chat: models.Chat{ID: -9}, Text: "чужой канал"}})
	if len(seen) != 2 || seen[0].Text != "Привет" || seen[0].Buttons || seen[1].Text != "Фото" || !seen[1].Buttons {
		t.Fatalf("unexpected posts %+v", seen)
	}
}

// Удаляется только служебная строка о закреплении, а не закреплённый пост; в чужом канале бот ничего не трогает.
func TestChannelPinNoticeIsRemoved(t *testing.T) {
	var deleted []string
	d, tg := editorialPair(t, func(http.ResponseWriter, *http.Request) { t.Error("the notice is not a post") }, func(w http.ResponseWriter, r *http.Request) {
		if !strings.HasSuffix(r.URL.Path, "/deleteMessage") || r.FormValue("chat_id") != "-8" {
			t.Errorf("unexpected call %s", r.URL.Path)
		}
		deleted = append(deleted, r.FormValue("message_id"))
		fmt.Fprint(w, `{"ok":true,"result":true}`)
	})
	for _, chat := range []int64{-8, -9} {
		var u models.Update
		raw := fmt.Sprintf(`{"channel_post":{"message_id":52,"date":1,"chat":{"id":%d,"type":"channel"},"pinned_message":{"message_id":51,"date":1,"chat":{"id":%d,"type":"channel"},"text":"Утро доброе"}}}`, chat, chat)
		if err := json.Unmarshal([]byte(raw), &u); err != nil {
			t.Fatal(err)
		}
		d.channelPost(t.Context(), tg, &u)
	}
	if !slices.Equal(deleted, []string{"52"}) {
		t.Fatalf("deleted %v", deleted)
	}
}
