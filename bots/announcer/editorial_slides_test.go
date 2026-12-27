package main

import (
	"encoding/base64"
	"fmt"
	"net/http"
	"strings"
	"testing"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

func TestATrialGoesAsACarouselWithOneButton(t *testing.T) {
	d, tg := editorialPair(t, func(http.ResponseWriter, *http.Request) { t.Error("unexpected API call") }, func(w http.ResponseWriter, r *http.Request) {
		if strings.HasSuffix(r.URL.Path, "/createForumTopic") {
			fmt.Fprint(w, `{"ok":true,"result":{"message_thread_id":11,"name":"x"}}`)
			return
		}
		if err := r.ParseMultipartForm(1 << 20); err != nil {
			t.Error(err)
		}
		post := r.FormValue("rich_message")
		for _, id := range []string{"cover", "slide1", "slide2"} {
			if !strings.Contains(post, `"id":"`+id+`"`) || !strings.Contains(post, "attach://"+id+".jpg") || len(r.MultipartForm.File[id+".jpg"]) != 1 {
				t.Errorf("нет картинки %s: %s", id, post)
			}
		}
		if kb := r.FormValue("reply_markup"); !strings.Contains(kb, "ed:reframe:5:2") || strings.Contains(kb, "publish") {
			t.Error("кнопки теста:", kb)
		}
		fmt.Fprint(w, `{"ok":true,"result":{"message_id":42}}`)
	})
	d.cache, d.chat = testRedis(t), -time.Now().UnixNano()
	pic := base64.StdEncoding.EncodeToString([]byte("jpg"))
	task := apiclient.EditorialTask{
		Id: 5, Revision: 2, Rubric: "weekend", Topic: "Выходные", State: apiclient.EditorialStateTesting, Actions: []string{"rewrite", "reframe"},
		Markdown: "<tg-slideshow>\n\n![](tg://photo?id=cover)\n![](tg://photo?id=slide1)\n![](tg://photo?id=slide2)\n\n</tg-slideshow>", CoverBase64: pic, SlidesBase64: []string{pic, pic},
	}
	if id, _, err := d.sendEditorial(t.Context(), tg, task); err != nil || id != 42 {
		t.Fatal(id, err)
	}
	if r, ok := parseEditorial("ed:reframe:5:2"); !ok || r.Action != "reframe" {
		t.Fatal(r, ok)
	}
	task.SlidesBase64 = []string{"%"}
	if _, _, err := d.sendEditorial(t.Context(), tg, task); !notDelivered(err) {
		t.Fatal("битый слайд — отказ до отправки", err)
	}
}
