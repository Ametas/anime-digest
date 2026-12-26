package apiclient

import (
	"context"
	"encoding/json"
	"io"
	"net/http"
	"net/url"
	"strings"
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
		case "/v1/catalog/source-search":
			_, _ = io.WriteString(w, `{"source":"catalog","status":"empty","page":2,"items":[],"franchises":[],"has_more":false}`)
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

	if _, err := h.SearchSource(ctx, MediaTypeAnime, "", "атака титанов", 2, 8, false); err != nil {
		t.Fatal(err)
	}
	path, q := query(t, uri)
	if method != "GET" || path != "/v1/catalog/source-search" || q.Has("source") || q.Get("q") != "атака титанов" || q.Get("limit") != "8" || q.Get("page") != "2" {
		t.Errorf("поиск: %s %s", method, uri)
	}

	st := Watching
	page, err := h.DiaryList(ctx, MediaTypeManga, &st, Name, 0, 0, "cur sor", 8)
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
	if _, err := h.DiaryList(ctx, MediaTypeAnime, nil, Recent, 0, 0, "", 8); err != nil {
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
	sum, err := h.DiarySummary(ctx, MediaTypeAnime)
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

func TestImportCallsParseJobsAndTheActiveSlot(t *testing.T) {
	const job = `{"id":"6e068cea-75fe-45e6-839d-ad5a05c20925","source":"shikimori","username":"morr","status":"running","total":340,"processed":120,"added":100,"skipped":5,"skipped_adult":3,"not_found":2,"over_limit":10,"error":null,"created_at":"2026-03-01T12:00:00Z","finished_at":null}`
	var method, path, body string
	h := newTestHub(t, func(w http.ResponseWriter, r *http.Request) {
		method, path = r.Method, r.URL.Path
		b, _ := io.ReadAll(r.Body)
		body = string(b)
		w.Header().Set("Content-Type", "application/json")
		switch {
		case r.Method == http.MethodPost:
			w.WriteHeader(http.StatusAccepted)
			_, _ = io.WriteString(w, job)
		case r.URL.Path == "/v1/me/diary/imports/active":
			if r.Header.Get(OnBehalfOfHeader) == "2" {
				_, _ = io.WriteString(w, `{"job":null}`)
				return
			}
			_, _ = io.WriteString(w, `{"job":`+job+`}`)
		default:
			_, _ = io.WriteString(w, job)
		}
	})
	ctx := WithUser(context.Background(), 1)

	j, err := h.ImportStart(ctx, MediaTypeAnime, "shikimori", "morr")
	if err != nil || method != "POST" || body != `{"source":"shikimori","username":"morr"}` {
		t.Fatalf("старт: %v %s %s", err, method, body)
	}
	if j.Total != 340 || j.Processed != 120 || j.OverLimit != 10 || j.Status != "running" {
		t.Errorf("разбор задачи: %+v", j)
	}
	if _, err := h.ImportGet(ctx, j.Id.String()); err != nil || path != "/v1/me/diary/imports/"+j.Id.String() {
		t.Errorf("чтение: %v %s", err, path)
	}
	if _, err := h.ImportGet(ctx, "not-a-uuid"); err == nil {
		t.Error("испорченный id отвергается до запроса")
	}
	a, err := h.ImportActive(ctx)
	if err != nil || a == nil || a.Username != "morr" {
		t.Errorf("активная: %+v %v", a, err)
	}
	none, err := h.ImportActive(WithUser(context.Background(), 2))
	if err != nil || none != nil {
		t.Errorf("нет активной: %+v %v", none, err)
	}
}

func TestImportStartFileSendsTheRawBodyWithTheNameInTheQuery(t *testing.T) {
	const job = `{"id":"6e068cea-75fe-45e6-839d-ad5a05c20925","source":"file","username":"my list.xml","status":"failed","total":0,"processed":0,"added":0,"skipped":0,"skipped_adult":0,"not_found":0,"over_limit":0,"error":"file_not_mal_xml","created_at":"2026-03-01T12:00:00Z","finished_at":"2026-03-01T12:00:00Z"}`
	var method, path, rawQuery, ctype, body string
	h := newTestHub(t, func(w http.ResponseWriter, r *http.Request) {
		method, path, rawQuery, ctype = r.Method, r.URL.Path, r.URL.RawQuery, r.Header.Get("Content-Type")
		b, _ := io.ReadAll(r.Body)
		body = string(b)
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusAccepted)
		_, _ = io.WriteString(w, job)
	})
	ctx := WithUser(context.Background(), 1)
	j, err := h.ImportStartFile(ctx, "my list.xml", strings.NewReader("<myanimelist/>"))
	if err != nil || method != "POST" || path != "/v1/me/diary/imports/file" || body != "<myanimelist/>" || ctype != "application/octet-stream" {
		t.Fatalf("запрос: %v %s %s %q %q", err, method, path, ctype, body)
	}
	if rawQuery != "name=my+list.xml" && rawQuery != "name=my%20list.xml" {
		t.Errorf("имя файла в запросе: %q", rawQuery)
	}
	if j.Source != "file" || j.Status != "failed" || j.Error == nil || *j.Error != "file_not_mal_xml" {
		t.Errorf("разбор задачи: %+v", j)
	}
	// без имени параметра нет
	if _, err := h.ImportStartFile(ctx, "", strings.NewReader("x")); err != nil || rawQuery != "" {
		t.Errorf("без имени: %v %q", err, rawQuery)
	}
}
