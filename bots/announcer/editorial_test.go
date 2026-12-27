package main

import (
	"context"
	"encoding/json"
	"fmt"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"slices"
	"strings"
	"sync/atomic"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"
)

func editorialPair(t *testing.T, api, telegram http.HandlerFunc) (digestTransport, *bot.Bot) {
	t.Helper()
	srv := httptest.NewServer(api)
	t.Cleanup(srv.Close)
	fake := httptest.NewServer(telegram)
	t.Cleanup(fake.Close)
	hub, err := apiclient.NewHub(srv.URL, "editorial")
	if err != nil {
		t.Fatal(err)
	}
	tg, err := bot.New(testToken, bot.WithSkipGetMe(), bot.WithServerURL(fake.URL))
	if err != nil {
		t.Fatal(err)
	}
	return digestTransport{chat: -7, channel: -8, api: hub, log: slog.Default()}, tg
}

func TestEditorialPublishTimeoutAcknowledgedOnce(t *testing.T) {
	var sends, polls, acks atomic.Int32
	d, tg := editorialPair(t, func(w http.ResponseWriter, r *http.Request) {
		var q apiclient.EditorialRequest
		if json.NewDecoder(r.Body).Decode(&q) != nil || r.URL.Path != "/v1/channel/editorial" || q.Channel != -8 || r.Header.Get("X-Service-Token") != "editorial" {
			t.Error("wrong request")
		}
		w.Header().Set("Content-Type", "application/json")
		if q.Action == "poll" {
			if polls.Add(1) == 1 {
				fmt.Fprint(w, `{"accepted":true,"task":{"id":12,"revision":3,"state":"publishing","markdown":"![](tg://photo?id=cover)","cover_base64":"YWJj"}}`)
				return
			}
		} else {
			if q.Id != 12 || q.Revision != 3 || q.Action != "publishing" || q.MessageId != 0 || q.Refused == nil || *q.Refused {
				t.Errorf("bad ack %+v", q)
			}
			acks.Add(1)
		}
		fmt.Fprint(w, `{"accepted":true}`)
	}, func(w http.ResponseWriter, r *http.Request) {
		sends.Add(1)
		if !strings.HasSuffix(r.URL.Path, "/sendRichMessage") || r.FormValue("chat_id") != "-8" || r.FormValue("reply_markup") != "" || !strings.Contains(r.FormValue("rich_message"), "tg://photo?id=cover") {
			t.Error("invalid channel message")
		}
		http.Error(w, "gateway timeout", http.StatusGatewayTimeout)
	})
	if err := d.drainEditorial(t.Context(), tg); err != nil {
		t.Fatal(err)
	}
	if sends.Load() != 1 || acks.Load() != 1 || polls.Load() != 2 {
		t.Fatal("unexpected repeat")
	}
}

func TestEditorialOnlyModeratorReplyToOurPreview(t *testing.T) {
	var actions atomic.Int32
	d, tg := editorialPair(t, func(w http.ResponseWriter, r *http.Request) {
		var q apiclient.EditorialRequest
		if json.NewDecoder(r.Body).Decode(&q) != nil || q.Actor != 55 || q.MessageId != 49 || q.Channel != -8 || q.Id != 12 || q.Revision != 2 || q.Action != "rewrite" || q.Note != "Без пафоса" {
			t.Errorf("wrong action %+v", q)
		}
		actions.Add(1)
		w.Header().Set("Content-Type", "application/json")
		fmt.Fprint(w, `{"accepted":true}`)
	}, func(w http.ResponseWriter, r *http.Request) {
		if strings.HasSuffix(r.URL.Path, "/getChatMember") {
			status := "member"
			if r.FormValue("user_id") == "55" {
				status = "administrator"
			}
			fmt.Fprintf(w, `{"ok":true,"result":{"status":"%s"}}`, status)
			return
		}
		fmt.Fprint(w, `{"ok":true,"result":{"message_id":50}}`)
	})
	kb := controls(12, 2, false, []string{"rewrite"})
	for _, c := range []struct{ chat, who, author int64 }{{-7, 54, 123}, {-6, 55, 123}, {-7, 55, 124}, {-7, 55, 123}} {
		message := &models.Message{Chat: models.Chat{ID: c.chat}, From: &models.User{ID: c.who}, Text: "Без пафоса",
			ReplyToMessage: &models.Message{ID: 49, Chat: models.Chat{ID: -7}, From: &models.User{ID: c.author, IsBot: true}, ReplyMarkup: &kb}}
		d.editorialNote(t.Context(), tg, &models.Update{Message: message})
	}
	if actions.Load() != 1 {
		t.Fatalf("expected one authorized action, got %d", actions.Load())
	}
	for _, data := range []string{"ed:publish:0:1", "ed:publish:1:-1", "ed:publish:1:2147483648", "ed:poll:1:1", "ed:publish:5:2:1", "morning:approve:2"} {
		if _, ok := parseEditorial(data); ok {
			t.Errorf("accepted %q", data)
		}
	}
}

// Явный отказ Telegram API различает: такую отправку можно безопасно повторить.
func TestEditorialRefusalIsReported(t *testing.T) {
	for _, c := range []struct {
		name, state, body string
		refused           bool
	}{
		{"лимит", "publishing", `{"ok":false,"error_code":429,"description":"Too Many Requests","parameters":{"retry_after":5}}`, true},
		{"нет прав", "publishing", `{"ok":false,"error_code":403,"description":"Forbidden"}`, true},
		{"сбой сервера", "publishing", `{"ok":false,"error_code":502,"description":"Bad Gateway"}`, false},
		{"неизвестное состояние", "queued", `{"ok":true,"result":{"message_id":1}}`, true},
	} {
		t.Run(c.name, func(t *testing.T) {
			var acks atomic.Int32
			d, tg := editorialPair(t, func(w http.ResponseWriter, r *http.Request) {
				var q apiclient.EditorialRequest
				_ = json.NewDecoder(r.Body).Decode(&q)
				w.Header().Set("Content-Type", "application/json")
				if q.Action == "poll" {
					if acks.Load() == 0 {
						fmt.Fprintf(w, `{"accepted":true,"task":{"id":12,"revision":3,"rubric":"binge","topic":"Залпом","state":"%s","markdown":"x","cover_base64":"YWJj"}}`, c.state)
						return
					}
				} else {
					acks.Add(1)
					if q.MessageId != 0 || q.Refused == nil || *q.Refused != c.refused {
						t.Errorf("bad ack %+v", q)
					}
				}
				fmt.Fprint(w, `{"accepted":true}`)
			}, func(w http.ResponseWriter, _ *http.Request) { fmt.Fprint(w, c.body) })
			if err := d.drainEditorial(t.Context(), tg); err != nil || acks.Load() != 1 {
				t.Fatal(err, acks.Load())
			}
		})
	}
}

func TestEditorialNoticeGoesToTheRubricTopic(t *testing.T) {
	cache := testRedis(t)
	var sent []string
	d, tg := editorialPair(t, func(http.ResponseWriter, *http.Request) { t.Error("API не нужен") }, func(w http.ResponseWriter, r *http.Request) {
		if strings.HasSuffix(r.URL.Path, "/createForumTopic") {
			sent = append(sent, "тема "+r.FormValue("name"))
			fmt.Fprint(w, `{"ok":true,"result":{"message_thread_id":31,"name":"x"}}`)
			return
		}
		if r.FormValue("chat_id") != "-7" || r.FormValue("message_thread_id") != "31" {
			t.Errorf("wrong destination %v", r.Form)
		}
		sent = append(sent, r.FormValue("text"))
		fmt.Fprint(w, `{"ok":true,"result":{"message_id":50}}`)
	})
	d.cache = cache
	forget := func() { cache.Del(context.Background(), "announcer:topic:-7:binge:reviewing") }
	forget()
	t.Cleanup(forget)
	for _, data := range []string{
		`{"id":1,"revision":2,"rubric":"binge","topic":"Залпом","test":false,"reason":"shrunk","detail":"Тайтл 100%"}`,
		`{"id":1,"revision":2,"rubric":"binge","topic":"Залпом","test":false,"reason":"future","detail":""}`,
		`broken`,
	} {
		if err := d.editorialNotice(t.Context(), tg, data); err != nil {
			t.Fatal(err)
		}
	}
	if len(sent) != 2 || sent[0] != "тема Редакция · Залпом" || !strings.Contains(sent[1], "выпало: Тайтл 100%.") {
		t.Errorf("отправлено %q", sent)
	}
}

func TestExtraButtonsSurviveApproval(t *testing.T) {
	var edited string
	d, tg := editorialPair(t, func(w http.ResponseWriter, _ *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		fmt.Fprint(w, `{"accepted":true}`)
	}, func(w http.ResponseWriter, r *http.Request) {
		if strings.HasSuffix(r.URL.Path, "/getChatMember") {
			fmt.Fprint(w, `{"ok":true,"result":{"status":"administrator"}}`)
			return
		}
		edited = r.FormValue("reply_markup")
		fmt.Fprint(w, `{"ok":true,"result":true}`)
	})
	for _, reselect := range []bool{true, false} {
		extra := []string{"rewrite"}
		if reselect {
			extra = append(extra, "reselect", "reframe")
		}
		kb := controls(12, 2, false, extra)
		m := &models.Message{ID: 49, Chat: models.Chat{ID: -7}, From: &models.User{ID: 123, IsBot: true}, ReplyMarkup: &kb}
		if got := d.moderateEditorial(t.Context(), tg, m, &models.User{ID: 55}, "ed:approve:12:2", ""); got != "Одобрено по расписанию" {
			t.Fatal(got)
		}
		if strings.Contains(edited, "ed:reselect:12:2") != reselect || strings.Contains(edited, "ed:reframe:12:2") != reselect || strings.Contains(edited, "ed:approve") {
			t.Errorf("reselect=%v: %s", reselect, edited)
		}
	}
	if _, ok := parseEditorial("ed:reselect:12:2"); !ok {
		t.Error("действие не распознано")
	}
}

// Одобренное превью закрепляется, снятое с выхода открепляется; ошибки Telegram очередь не останавливают.
func TestPreviewPinFollowsTheApproval(t *testing.T) {
	var calls []string
	d, tg := editorialPair(t, func(http.ResponseWriter, *http.Request) { t.Error("API не нужен") }, func(w http.ResponseWriter, r *http.Request) {
		calls = append(calls, r.URL.Path[strings.LastIndex(r.URL.Path, "/")+1:]+" "+r.FormValue("chat_id")+" "+r.FormValue("message_id"))
		if strings.HasSuffix(r.URL.Path, "/unpinChatMessage") {
			fmt.Fprint(w, `{"ok":false,"error_code":400,"description":"Bad Request: message to unpin not found"}`)
			return
		}
		fmt.Fprint(w, `{"ok":true,"result":true}`)
	})
	for _, data := range []string{`{"message_id":49,"pinned":true}`, `{"message_id":49,"pinned":false}`, `{"message_id":0,"pinned":true}`, `broken`} {
		d.pinPreview(t.Context(), tg, data)
	}
	if want := []string{"pinChatMessage -7 49", "unpinChatMessage -7 49"}; !slices.Equal(calls, want) {
		t.Errorf("вызовы %q", calls)
	}
}

// Модератор должен узнать, что прежнее одобрение на новую версию не переходит.
func TestRewritingAnApprovedEditionSaysThatApprovalIsGone(t *testing.T) {
	d, tg := editorialPair(t, func(w http.ResponseWriter, _ *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		fmt.Fprint(w, `{"accepted":true}`)
	}, func(w http.ResponseWriter, r *http.Request) {
		if strings.HasSuffix(r.URL.Path, "/getChatMember") {
			fmt.Fprint(w, `{"ok":true,"result":{"status":"administrator"}}`)
			return
		}
		fmt.Fprint(w, `{"ok":true,"result":true}`)
	})
	for _, approved := range []bool{true, false} {
		kb := controls(12, 2, approved, []string{"rewrite"})
		m := &models.Message{ID: 49, Chat: models.Chat{ID: -7}, From: &models.User{ID: 123, IsBot: true}, ReplyMarkup: &kb}
		got := d.moderateEditorial(t.Context(), tg, m, &models.User{ID: 55}, "ed:rewrite:12:2", "")
		if strings.Contains(got, "Одобрение снято") != approved {
			t.Errorf("approved=%v: %q", approved, got)
		}
	}
}

// У канала манги своя очередь и свой адрес, а кнопки превью у обоих каналов одинаковые: чей это выпуск, решает API.
func TestTheMangaChannelHasItsOwnQueueAndAddress(t *testing.T) {
	var sent, sentTo atomic.Int64
	d, tg := editorialPair(t, func(w http.ResponseWriter, r *http.Request) {
		var q apiclient.EditorialRequest
		_ = json.NewDecoder(r.Body).Decode(&q)
		w.Header().Set("Content-Type", "application/json")
		manga := q.Channel == -9
		switch {
		case q.Action == "poll" && manga && sent.Load() == 0:
			fmt.Fprint(w, `{"accepted":true,"task":{"id":12,"revision":3,"state":"publishing","markdown":"x","cover_base64":"YWJj"}}`)
		case q.Action == "poll":
			fmt.Fprint(w, `{"accepted":true}`)
		default:
			fmt.Fprintf(w, `{"accepted":%t}`, manga)
		}
	}, func(w http.ResponseWriter, r *http.Request) {
		if strings.HasSuffix(r.URL.Path, "/getChatMember") {
			fmt.Fprint(w, `{"ok":true,"result":{"status":"administrator"}}`)
			return
		}
		if strings.HasSuffix(r.URL.Path, "/sendRichMessage") {
			sent.Add(1)
			var chat int64
			_, _ = fmt.Sscan(r.FormValue("chat_id"), &chat)
			sentTo.Store(chat)
		}
		fmt.Fprint(w, `{"ok":true,"result":{"message_id":50}}`)
	})
	d.manga = -9
	if err := d.drainEditorial(t.Context(), tg); err != nil || sent.Load() != 1 || sentTo.Load() != -9 {
		t.Fatalf("пост манги: %v, сообщений %d в %d", err, sent.Load(), sentTo.Load())
	}
	kb := controls(12, 3, false, nil)
	preview := &models.Message{ID: 49, Chat: models.Chat{ID: -7}, From: &models.User{ID: 123, IsBot: true}, ReplyMarkup: &kb}
	if got := d.moderateEditorial(t.Context(), tg, preview, &models.User{ID: 55}, "ed:approve:12:3", ""); got != "Одобрено по расписанию" {
		t.Errorf("решение: %q", got)
	}
	d.manga = 0
	if got := d.moderateEditorial(t.Context(), tg, preview, &models.User{ID: 55}, "ed:approve:12:3", ""); got != "Выпуск недоступен или уже изменён" {
		t.Errorf("без канала манги: %q", got)
	}
}
