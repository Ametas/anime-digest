package main

import (
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"github.com/go-telegram/bot"
	"github.com/redis/go-redis/v9"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

func TestDigestTopics(t *testing.T) {
	for _, rubric := range []string{"morning", "binge", "other"} {
		t.Run(rubric, func(t *testing.T) { checkTopics(t, rubric) })
	}
}

// testRedis подключается к Redis из TEST_REDIS_URL; без него тест пропускается.
func testRedis(t *testing.T) *redis.Client {
	t.Helper()
	url := os.Getenv("TEST_REDIS_URL")
	if url == "" {
		t.Skip("нужен TEST_REDIS_URL")
	}
	opts, err := redis.ParseURL(url)
	if err != nil {
		t.Fatal(err)
	}
	cache := redis.NewClient(opts)
	t.Cleanup(func() { _ = cache.Close() })
	return cache
}

func checkTopics(t *testing.T, rubric string) {
	cache := testRedis(t)
	d := digestTransport{chat: -time.Now().UnixNano(), channel: -101, cache: cache}
	var topics, photos atomic.Int32
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		_ = r.ParseMultipartForm(1 << 20)
		if r.FormValue("chat_id") != fmt.Sprint(d.chat) {
			t.Error("wrong chat")
		}
		switch {
		case strings.HasSuffix(r.URL.Path, "/createForumTopic"):
			if rubric != "morning" && !strings.HasSuffix(r.FormValue("name"), " · Проверка") {
				t.Error("topic came from the bot instead of API")
			}
			fmt.Fprintf(w, `{"ok":true,"result":{"message_thread_id":%d}}`, 10+topics.Add(1))
		case strings.HasSuffix(r.URL.Path, "/sendRichMessage"):
			if !strings.Contains(r.FormValue("rich_message"), "tg://photo?id=cover") || len(r.MultipartForm.File["cover.jpg"]) != 1 {
				t.Error("rich cover missing")
			}
			n := photos.Add(1)
			review := n == 3
			if (r.FormValue("reply_markup") != "") != review {
				t.Error("wrong approval controls")
			}
			if (!review && r.FormValue("message_thread_id") != "11") || (review && r.FormValue("message_thread_id") != "12") {
				t.Error("wrong topic")
			}
			fmt.Fprint(w, `{"ok":true,"result":{"message_id":42}}`)
		default:
			t.Errorf("unexpected Telegram request %s", r.URL.Path)
		}
	}))
	defer server.Close()
	tg, err := bot.New(testToken, bot.WithSkipGetMe(), bot.WithServerURL(server.URL))
	if err != nil {
		t.Fatal(err)
	}
	md := "![](tg://photo?id=cover)\n\nТест"
	for _, state := range []string{"testing", "testing", "reviewing"} {
		key := fmt.Sprintf("announcer:topic:%d:%s:%s", d.chat, rubric, state)
		defer cache.Del(t.Context(), key)
		var id int
		var err error
		if rubric != "morning" {
			id, _, err = d.sendEditorial(t.Context(), tg, apiclient.EditorialTask{Id: 42, Revision: 3, Rubric: apiclient.EditorialRubric(rubric), Topic: "Проверка", State: apiclient.EditorialState(state), Markdown: md, CoverBase64: "anBlZw=="})
		} else {
			id, err = d.deliver(t.Context(), tg, apiclient.DigestTask{State: state, Author: "Ая", DateLabel: "01.03.2026", Caption: "Тест", Markdown: &md, CoverBase64: new("anBlZw==")})
		}
		if err != nil || id != 42 {
			t.Fatal(id, err)
		}
	}
	if topics.Load() != 2 || photos.Load() != 3 {
		t.Fatal("topics not reused")
	}
}

func TestDigestEditsSameRichMessage(t *testing.T) {
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if err := r.ParseMultipartForm(1 << 20); err != nil {
			t.Error(err)
			return
		}
		if !strings.HasSuffix(r.URL.Path, "/editMessageText") || r.FormValue("message_id") != "27" || r.FormValue("chat_id") != "-101" {
			t.Error("expected edit of the pinned post")
		}
		if !strings.Contains(r.FormValue("rich_message"), "attach://cover.jpg") || len(r.MultipartForm.File["cover.jpg"]) != 1 {
			t.Error("missing attachment")
		}
		w.Header().Set("Content-Type", "application/json")
		fmt.Fprint(w, `{"ok":true,"result":{"message_id":27}}`)
	}))
	defer server.Close()
	tg, err := bot.New(testToken, bot.WithSkipGetMe(), bot.WithServerURL(server.URL))
	if err != nil {
		t.Fatal(err)
	}
	d := digestTransport{chat: -100, channel: -101}
	md := "![](tg://photo?id=cover)\n\nТест"
	id, err := d.deliver(t.Context(), tg, apiclient.DigestTask{State: "editing", MessageId: 27, Author: "Юки", DateLabel: "01.03.2026", Markdown: &md, CoverBase64: new("anBlZw==")})
	if err != nil || id != 27 {
		t.Fatal(id, err)
	}
}

func TestDigestUsesPreparedCover(t *testing.T) {
	// Без имени и даты локальный рендер невозможен.
	data, err := digestImage(apiclient.DigestTask{CoverBase64: new("anBlZw==")})
	if err != nil || string(data) != "jpeg" {
		t.Fatalf("prepared cover: %q, %v", data, err)
	}
	if _, err := digestImage(apiclient.DigestTask{CoverBase64: new("!")}); err == nil {
		t.Fatal("corrupt cover accepted")
	}
}
