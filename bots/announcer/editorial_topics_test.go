package main

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"slices"
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/go-telegram/bot/models"
)

// Опрос уходит вслед за постом ответом на него; отказ в опросе не портит подтверждение поста.
func TestPollFollowsThePost(t *testing.T) {
	for _, refused := range []bool{false, true} {
		var calls []string
		done := false
		d, tg := editorialPair(t, func(w http.ResponseWriter, r *http.Request) {
			var q apiclient.EditorialRequest
			_ = json.NewDecoder(r.Body).Decode(&q)
			w.Header().Set("Content-Type", "application/json")
			if q.Action == "poll" {
				if !done {
					fmt.Fprint(w, `{"accepted":true,"task":{"id":12,"revision":1,"state":"publishing","markdown":"x","cover_base64":"YWJj","reply_to":40,"poll":{"question":"Опенинг?","options":["Смотрю","Мотаю"]}}}`)
					return
				}
			} else {
				done = true
				want := int32(51)
				if refused {
					want = 0
				}
				if q.MessageId != 50 || q.PollId == nil || *q.PollId != want || *q.Refused {
					t.Errorf("bad ack %+v", q)
				}
			}
			fmt.Fprint(w, `{"accepted":true}`)
		}, func(w http.ResponseWriter, r *http.Request) {
			method := r.URL.Path[strings.LastIndex(r.URL.Path, "/")+1:]
			calls = append(calls, method+" "+r.FormValue("chat_id"))
			switch {
			case method == "sendRichMessage":
				if !strings.Contains(r.FormValue("reply_parameters"), `"message_id":40`) {
					t.Error("пост должен отвечать на исходный")
				}
				fmt.Fprint(w, `{"ok":true,"result":{"message_id":50}}`)
			case refused:
				fmt.Fprint(w, `{"ok":false,"error_code":400,"description":"Bad Request"}`)
			default:
				if !strings.Contains(r.FormValue("reply_parameters"), `"message_id":50`) || !strings.Contains(r.FormValue("options"), "Мотаю") {
					t.Errorf("wrong poll %v", r.Form)
				}
				fmt.Fprint(w, `{"ok":true,"result":{"message_id":51}}`)
			}
		})
		if err := d.drainEditorial(t.Context(), tg); err != nil {
			t.Fatal(err)
		}
		if !slices.Equal(calls, []string{"sendRichMessage -8", "sendPoll -8"}) {
			t.Errorf("calls %q", calls)
		}
	}
}

func TestTopicIsDecidedByAModerator(t *testing.T) {
	var verdicts []apiclient.EditorialTopicRequest
	var edited string
	d, tg := editorialPair(t, func(w http.ResponseWriter, r *http.Request) {
		var q apiclient.EditorialTopicRequest
		if json.NewDecoder(r.Body).Decode(&q) != nil || r.URL.Path != "/v1/channel/editorial/topic" {
			t.Error("wrong request")
		}
		verdicts = append(verdicts, q)
		w.Header().Set("Content-Type", "application/json")
		fmt.Fprint(w, `{"accepted":true}`)
	}, func(w http.ResponseWriter, r *http.Request) {
		if strings.HasSuffix(r.URL.Path, "/getChatMember") {
			status := "member"
			if r.FormValue("user_id") == "55" {
				status = "creator"
			}
			fmt.Fprintf(w, `{"ok":true,"result":{"status":"%s"}}`, status)
			return
		}
		edited = r.FormValue("text")
		fmt.Fprint(w, `{"ok":true,"result":{"message_id":49}}`)
	})
	query := func(user, author int64, data string) *models.CallbackQuery {
		m := &models.Message{ID: 49, Text: "Тема", Chat: models.Chat{ID: -7}, From: &models.User{ID: author, IsBot: true}}
		return &models.CallbackQuery{From: models.User{ID: user}, Data: data, Message: models.MaybeInaccessibleMessage{Message: m}}
	}
	for _, c := range []struct {
		user, author int64
		data, want   string
	}{
		{54, 123, "et:yes:3", "Нужны права администратора чата"},
		{55, 124, "et:yes:3", "Тема недоступна"},
		{55, 123, "et:maybe:3", "Тема недоступна"},
		{55, 123, "et:yes:0", "Тема недоступна"},
		{55, 123, "et:no:3", "Тема отклонена"},
	} {
		if got := d.decideTopic(t.Context(), tg, query(c.user, c.author, c.data)); got != c.want {
			t.Errorf("%+v: %q", c, got)
		}
	}
	if len(verdicts) != 1 || verdicts[0] != (apiclient.EditorialTopicRequest{Channel: -8, Id: 3, Approve: false, Actor: 55}) {
		t.Errorf("verdicts %+v", verdicts)
	}
	if edited != "Тема\n\nТема отклонена" {
		t.Errorf("edited %q", edited)
	}
}

// Telegram закрывает опрос один раз: если API не принял голоса, повтор берёт их из Redis.
func TestVotesSurviveALostAcknowledgement(t *testing.T) {
	cache := testRedis(t)
	forget := func() { cache.Del(context.Background(), "announcer:votes:-8:51") }
	forget()
	t.Cleanup(forget)
	stops, attempts := 0, 0
	d, tg := editorialPair(t, func(w http.ResponseWriter, r *http.Request) {
		var q apiclient.EditorialVotes
		_ = json.NewDecoder(r.Body).Decode(&q)
		if q.Id != 12 || !slices.Equal(q.Votes, []int32{4, 9}) {
			t.Errorf("wrong votes %+v", q)
		}
		w.Header().Set("Content-Type", "application/json")
		if attempts++; attempts == 1 {
			http.Error(w, `{"title":"x","status":400}`, http.StatusBadRequest)
			return
		}
		fmt.Fprint(w, `{"accepted":true}`)
	}, func(w http.ResponseWriter, _ *http.Request) {
		if stops++; stops > 1 {
			t.Error("повторное закрытие опроса")
		}
		fmt.Fprint(w, `{"ok":true,"result":{"id":"p","question":"?","is_closed":true,"options":[{"text":"а","voter_count":4},{"text":"б","voter_count":9}]}}`)
	})
	d.cache = cache
	event := `{"id":12,"poll_id":51}`
	if d.closePoll(t.Context(), tg, event) == nil {
		t.Error("ошибка API должна вернуть событие в очередь")
	}
	if err := d.closePoll(t.Context(), tg, event); err != nil {
		t.Fatal(err)
	}
}

// Цитаты приходят ответом на превью и никогда не попадают в канал.
func TestEvidenceStaysInModeration(t *testing.T) {
	cache := testRedis(t)
	key := "announcer:topic:-7:news:reviewing"
	cache.Set(t.Context(), key, 31, 0)
	t.Cleanup(func() { cache.Del(context.Background(), key) })
	for _, state := range []apiclient.EditorialState{apiclient.EditorialStateReviewing, apiclient.EditorialStatePublishing} {
		var evidence []string
		d, tg := editorialPair(t, func(http.ResponseWriter, *http.Request) {}, func(w http.ResponseWriter, r *http.Request) {
			if strings.HasSuffix(r.URL.Path, "/sendMessage") {
				if r.FormValue("chat_id") != "-7" || r.FormValue("message_thread_id") != "31" || !strings.Contains(r.FormValue("reply_parameters"), `"message_id":50`) || !strings.Contains(r.FormValue("link_preview_options"), "true") {
					t.Errorf("wrong evidence %v", r.Form)
				}
				evidence = append(evidence, r.FormValue("text"))
			}
			fmt.Fprint(w, `{"ok":true,"result":{"message_id":50}}`)
		})
		d.cache = cache
		quotes := "Цитаты"
		id, _, err := d.sendEditorial(t.Context(), tg, apiclient.EditorialTask{Id: 1, Revision: 1, Rubric: "news", Topic: "Новости", State: state, Markdown: "x", CoverBase64: "YWJj", Evidence: &quotes})
		if err != nil || id != 50 {
			t.Fatal(id, err)
		}
		if want := state == apiclient.EditorialStateReviewing; (len(evidence) == 1) != want {
			t.Errorf("%s: %q", state, evidence)
		}
	}
}

func TestTopicCardShowsOptionsOrFacts(t *testing.T) {
	var poll, scope topicEvent
	if err := json.Unmarshal([]byte(`{"id":1,"rubric":"thoughts","topic":"Мысли вслух","question":"Опенинг?","angle":"Спор","options":["Да","Нет"],"facts":[],"source":null}`), &poll); err != nil {
		t.Fatal(err)
	}
	if got := poll.text(); got != "Тема · Мысли вслух\n\nОпенинг?\n\nСпор\n\n• Да\n• Нет" {
		t.Errorf("%q", got)
	}
	if err := json.Unmarshal([]byte(`{"id":2,"rubric":"microscope","topic":"Под микроскопом","question":"Кадры","angle":"Почему","options":[],"facts":[{"fact":"Факт","quote":"q"}],"source":"https://source.example"}`), &scope); err != nil {
		t.Fatal(err)
	}
	if got := scope.text(); !strings.HasSuffix(got, "• Факт\n\nhttps://source.example") {
		t.Errorf("%q", got)
	}
	scope.Angle = strings.Repeat("я", 5000)
	if n := len([]rune(scope.text())); n != telegramText {
		t.Errorf("длина %d", n)
	}
}

// Номера опросов в каналах совпадают, поэтому закрываем опрос только там, где он вышел.
func TestThePollIsClosedInItsOwnChannel(t *testing.T) {
	cache := testRedis(t)
	forget := func() { cache.Del(context.Background(), "announcer:votes:-9:52") }
	forget()
	t.Cleanup(forget)
	var closed []string
	var saved []int64
	d, tg := editorialPair(t, func(w http.ResponseWriter, r *http.Request) {
		var q apiclient.EditorialVotes
		_ = json.NewDecoder(r.Body).Decode(&q)
		saved = append(saved, q.Channel)
		w.Header().Set("Content-Type", "application/json")
		fmt.Fprint(w, `{"accepted":true}`)
	}, func(w http.ResponseWriter, r *http.Request) {
		closed = append(closed, r.FormValue("chat_id"))
		fmt.Fprint(w, `{"ok":true,"result":{"id":"p","question":"?","is_closed":true,"options":[{"text":"а","voter_count":4}]}}`)
	})
	d.cache, d.manga = cache, -9
	if err := d.closePoll(t.Context(), tg, `{"id":12,"poll_id":52,"channel":-9}`); err != nil {
		t.Fatal(err)
	}
	// канал, которого у бота больше нет: ничего не закрываем
	if err := d.closePoll(t.Context(), tg, `{"id":13,"poll_id":52,"channel":-10}`); err != nil {
		t.Fatal(err)
	}
	if !slices.Equal(closed, []string{"-9"}) || !slices.Equal(saved, []int64{-9}) {
		t.Errorf("закрыт в %v, голоса для %v", closed, saved)
	}
}
