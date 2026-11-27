package apiclient

import (
	"context"
	"encoding/json"
	"io"
	"net/http"
	"net/url"
	"testing"
)

// query разбирает параметры запроса: порядок в URL значения не имеет.
func query(t *testing.T, uri string) (string, url.Values) {
	t.Helper()
	u, err := url.Parse(uri)
	if err != nil {
		t.Fatal(err)
	}
	return u.Path, u.Query()
}

const entryJSON = `{"title":{"id":7,"name":"Врата Штейна","name_orig":"Steins;Gate","release_status":"released","episodes_aired":24,"episodes_total":24},"status":"watching","progress":5,"rating":null,"note":null,"started_at":null,"finished_at":null,"updated_at":"2026-03-01T12:00:00Z","completed_now":false}`

func TestEntryPatchSendsOnlyTheFieldsThatWereSet(t *testing.T) {
	cases := []struct {
		name  string
		patch EntryPatch
		want  string
	}{
		{"только прогресс: rating и note не трогаем", EntryPatch{Progress: ptr(int32(6))}, `{"progress":6}`},
		{"оценка", EntryPatch{Rating: Value(int32(9))}, `{"rating":9}`},
		{"снять оценку", EntryPatch{Rating: Clear[int32]()}, `{"rating":null}`},
		{"заметка и очистка", EntryPatch{Note: Value("ок")}, `{"note":"ок"}`},
		{"снять заметку", EntryPatch{Note: Clear[string]()}, `{"note":null}`},
		{"статус", EntryPatch{Status: ptr(Completed)}, `{"status":"completed"}`},
		{"пусто", EntryPatch{}, `{}`},
	}
	for _, c := range cases {
		var got []byte
		h := newTestHub(t, func(w http.ResponseWriter, r *http.Request) {
			got, _ = io.ReadAll(r.Body)
			if r.Method != http.MethodPatch || r.URL.Path != "/v1/me/diary/entries/7" {
				t.Errorf("%s: %s %s", c.name, r.Method, r.URL.Path)
			}
			w.Header().Set("Content-Type", "application/json")
			_, _ = io.WriteString(w, entryJSON)
		})
		e, err := h.DiaryPatch(WithUser(context.Background(), 1), 7, c.patch)
		if err != nil {
			t.Fatal(c.name, err)
		}
		if string(got) != c.want {
			t.Errorf("%s: тело %s, ожидали %s", c.name, got, c.want)
		}
		if e.Progress != 5 || e.Title.Name != "Врата Штейна" {
			t.Errorf("%s: ответ разобран неверно: %+v", c.name, e)
		}
	}
}

func ptr[T any](v T) *T { return &v }

func TestDiaryCallsUseTheDocumentedPathsAndParameters(t *testing.T) {
	var method, uri string
	h := newTestHub(t, func(w http.ResponseWriter, r *http.Request) {
		method, uri = r.Method, r.URL.RequestURI()
		w.Header().Set("Content-Type", "application/json")
		switch r.URL.Path {
		case "/v1/catalog/search":
			_, _ = io.WriteString(w, `{"items":[],"has_more":false,"next_offset":null,"from_shikimori":false}`)
		case "/v1/me/diary/entries":
			if r.Method == http.MethodPost {
				w.WriteHeader(http.StatusCreated)
				_, _ = io.WriteString(w, `{"created":true,"entry":`+entryJSON+`}`)
				return
			}
			_, _ = io.WriteString(w, `{"items":[`+entryJSON+`],"next_cursor":"abc"}`)
		case "/v1/me/diary/summary":
			_, _ = io.WriteString(w, `{"counts":{"planned":1,"watching":2,"completed":3,"on_hold":0,"dropped":0},"total":6,"limit":300,"used":6,"remaining":294}`)
		default:
			w.WriteHeader(http.StatusNoContent)
		}
	})
	ctx := WithUser(context.Background(), 1)

	if _, err := h.Search(ctx, "атака титанов", 8, 16); err != nil {
		t.Fatal(err)
	}
	path, q := query(t, uri)
	if method != "GET" || path != "/v1/catalog/search" || q.Get("q") != "атака титанов" || q.Get("limit") != "8" || q.Get("offset") != "16" {
		t.Errorf("поиск: %s %s", method, uri)
	}

	st := Watching
	page, err := h.DiaryList(ctx, &st, Name, "cur sor", 8)
	if err != nil {
		t.Fatal(err)
	}
	path, q = query(t, uri)
	if path != "/v1/me/diary/entries" || q.Get("cursor") != "cur sor" || q.Get("limit") != "8" || q.Get("sort") != "name" || q.Get("status") != "watching" {
		t.Errorf("список: %s", uri)
	}
	if page.NextCursor == nil || *page.NextCursor != "abc" {
		t.Errorf("курсор: %+v", page)
	}
	if _, err := h.DiaryList(ctx, nil, Recent, "", 8); err != nil {
		t.Fatal(err)
	}
	_, q = query(t, uri)
	if q.Has("cursor") || q.Has("status") || q.Get("sort") != "recent" || q.Get("limit") != "8" {
		t.Errorf("первая страница без курсора и статуса: %s", uri)
	}

	res, err := h.DiaryAdd(ctx, CreateEntry{TitleId: 7})
	if err != nil || !res.Created {
		t.Fatalf("добавление: %+v %v", res, err)
	}
	sum, err := h.DiarySummary(ctx)
	if err != nil || sum.Counts.Watching != 2 || sum.Remaining == nil || *sum.Remaining != 294 {
		t.Fatalf("сводка: %+v %v", sum, err)
	}
	if err := h.DiaryDelete(ctx, 7); err != nil || method != "DELETE" {
		t.Fatalf("удаление: %v %s", err, method)
	}
}

func TestDiaryErrorsBecomeTypedAndDeleteReportsThem(t *testing.T) {
	h := newTestHub(t, func(w http.ResponseWriter, _ *http.Request) {
		w.Header().Set("Content-Type", "application/problem+json")
		w.WriteHeader(http.StatusNotFound)
		_, _ = io.WriteString(w, `{"type":"x","title":"Not found","status":404,"code":"not_found","detail":"entry not found"}`)
	})
	ctx := WithUser(context.Background(), 1)
	if err := h.DiaryDelete(ctx, 7); !IsCode(err, "not_found") {
		t.Errorf("удаление: %v", err)
	}
	if _, err := h.DiaryPatch(ctx, 7, EntryPatch{Progress: ptr(int32(1))}); !IsCode(err, "not_found") {
		t.Errorf("patch: %v", err)
	}
	var m map[string]any
	if b, _ := json.Marshal(EntryPatch{}); json.Unmarshal(b, &m) != nil || len(m) != 0 {
		t.Errorf("пустой patch: %s", b)
	}
}
