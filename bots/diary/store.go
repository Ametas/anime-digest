package main

import (
	"context"
	"encoding/json"
	"fmt"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/redis/go-redis/v9"

	"github.com/ametas/anime-digest/libs/go/spa"
)

// Состояние диалога (FSM). Всё остальное в боте без состояния. Лежит в Redis с TTL ~10 минут и переживает рестарт бота.
const (
	fsmSearch  = "search"  // ждём текст поиска
	fsmNote    = "note"    // ждём текст заметки (TitleID, Back)
	fsmNick    = "nick"    // ждём ник для импорта
	fsmEpisode = "episode" // ждём номер серии (TitleID, Back)
	fsmLead    = "lead"    // ждём время уведомления текстом, Pro (TitleID, Back)

	fsmTTL = 10 * time.Minute
	// Курсоры страниц и кеш постеров живут дольше FSM.
	cacheTTL = time.Hour
	// Текущий поиск (запрос, источник, страницы) живёт недолго: после истечения запрос просят повторить.
	searchTTL = 30 * time.Minute
)

// SearchState — текущий поиск пользователя. ID короткий и лежит в callback_data кнопок экрана: нажатие на кнопку устаревшего экрана
// (поиск уже другой) распознаётся и не применяется к чужому состоянию. Переключение источника не теряет запрос и страницы других источников.
type SearchState struct {
	ID     string         `json:"id"`
	Query  string         `json:"q"`
	Source string         `json:"s,omitempty"`
	Mode   string         `json:"m,omitempty"` // режим выдачи: "t" по тайтлам (по умолчанию) или "f" по франшизам
	Pages  map[string]int `json:"p,omitempty"`
}

// Page — страница, на которой пользователь остановился в источнике (1, если не листал).
func (s SearchState) Page(source string) int {
	if n := s.Pages[source]; n > 0 {
		return n
	}
	return 1
}

// WithPage возвращает копию состояния с запомненной страницей источника.
func (s SearchState) WithPage(source string, page int) SearchState {
	pages := make(map[string]int, len(s.Pages)+1)
	for k, v := range s.Pages {
		pages[k] = v
	}
	pages[source] = page
	s.Pages = pages
	return s
}

// FSM — что бот ждёт от пользователя. MsgID — сообщение, которое нужно править (то самое «живое» сообщение).
type FSM struct {
	Kind    string
	MsgID   int
	TitleID int64
	Back    string
}

func (f FSM) encode() string {
	return strings.Join([]string{f.Kind, strconv.Itoa(f.MsgID), strconv.FormatInt(f.TitleID, 10), f.Back}, "|")
}

func decodeFSM(s string) FSM {
	p := strings.SplitN(s, "|", 4)
	if len(p) != 4 {
		return FSM{}
	}
	msg, _ := strconv.Atoi(p[1])
	id, _ := strconv.ParseInt(p[2], 10, 64)
	return FSM{Kind: p[0], MsgID: msg, TitleID: id, Back: p[3]}
}

// Store — хранилище бота: FSM, последний поиск, курсоры списков, живой экран и кеш постеров. Ключи принадлежат этому боту.
type Store interface {
	SetFSM(ctx context.Context, user int64, f FSM) error
	FSM(ctx context.Context, user int64) (FSM, error)
	ClearFSM(ctx context.Context, user int64) error

	// Текущий поиск; ok=false — состояния нет (не искали или оно истекло).
	SetSearch(ctx context.Context, user int64, st SearchState) error
	Search(ctx context.Context, user int64) (SearchState, bool, error)

	// Курсоры страниц списка: на странице N лежит курсор для её загрузки (в callback_data он не помещается).
	SetCursor(ctx context.Context, user int64, view string, page int, cursor string) error
	Cursor(ctx context.Context, user int64, view string, page int) (string, bool, error)

	// Подписка на озвучку по тайтлу (последнее, что сообщил API при показе карточки): чтобы кнопка не пропадала на экранах, собранных из записи дневника.
	SetDub(ctx context.Context, user, title int64, available, subscribed bool) error
	Dub(ctx context.Context, user, title int64) (available, subscribed, ok bool, err error)

	// Живое сообщение чата и кеш постеров (file_id, «плохие» постеры) — общий слой экранов.
	spa.Store
}

type redisStore struct {
	c redis.Cmdable
	spa.RedisStore
}

func newRedisStore(c redis.Cmdable) redisStore {
	return redisStore{c: c, RedisStore: spa.RedisStore{C: c, Prefix: "diary:"}}
}

func (r redisStore) get(ctx context.Context, key string) (string, bool, error) {
	v, err := r.c.Get(ctx, key).Result()
	if err == redis.Nil {
		return "", false, nil
	}
	return v, err == nil, err
}

func (r redisStore) SetFSM(ctx context.Context, u int64, f FSM) error {
	return r.c.Set(ctx, fmt.Sprintf("diary:fsm:%d", u), f.encode(), fsmTTL).Err()
}

func (r redisStore) FSM(ctx context.Context, u int64) (FSM, error) {
	v, _, err := r.get(ctx, fmt.Sprintf("diary:fsm:%d", u))
	return decodeFSM(v), err
}

func (r redisStore) ClearFSM(ctx context.Context, u int64) error {
	return r.c.Del(ctx, fmt.Sprintf("diary:fsm:%d", u)).Err()
}

func (r redisStore) SetSearch(ctx context.Context, u int64, st SearchState) error {
	raw, err := json.Marshal(st)
	if err != nil {
		return err
	}
	return r.c.Set(ctx, fmt.Sprintf("diary:srch:%d", u), raw, searchTTL).Err()
}

func (r redisStore) Search(ctx context.Context, u int64) (SearchState, bool, error) {
	v, ok, err := r.get(ctx, fmt.Sprintf("diary:srch:%d", u))
	if err != nil || !ok {
		return SearchState{}, false, err
	}
	var st SearchState
	if json.Unmarshal([]byte(v), &st) != nil || st.ID == "" || st.Query == "" {
		return SearchState{}, false, nil
	}
	return st, true, nil
}

func (r redisStore) SetDub(ctx context.Context, u, title int64, available, subscribed bool) error {
	return r.c.Set(ctx, fmt.Sprintf("diary:dub:%d:%d", u, title), dubFlags(available, subscribed), cacheTTL).Err()
}

func (r redisStore) Dub(ctx context.Context, u, title int64) (bool, bool, bool, error) {
	v, ok, err := r.get(ctx, fmt.Sprintf("diary:dub:%d:%d", u, title))
	if err != nil || !ok {
		return false, false, false, err
	}
	return v[:1] == "1", v[1:] == "1", true, nil
}

func dubFlags(available, subscribed bool) string {
	b := func(v bool) string {
		if v {
			return "1"
		}
		return "0"
	}
	return b(available) + b(subscribed)
}

func (r redisStore) SetCursor(ctx context.Context, u int64, view string, page int, cursor string) error {
	return r.c.Set(ctx, fmt.Sprintf("diary:cur:%d:%s:%d", u, view, page), cursor, cacheTTL).Err()
}

func (r redisStore) Cursor(ctx context.Context, u int64, view string, page int) (string, bool, error) {
	return r.get(ctx, fmt.Sprintf("diary:cur:%d:%s:%d", u, view, page))
}

// memStore — в памяти, для тестов.
type memStore struct {
	*spa.MemStore
	mu  sync.Mutex
	fsm map[int64]FSM
	q   map[int64]SearchState
	cur map[string]string
	dub map[string]string
}

func newMemStore() *memStore {
	return &memStore{MemStore: spa.NewMemStore(), fsm: map[int64]FSM{}, q: map[int64]SearchState{}, cur: map[string]string{}, dub: map[string]string{}}
}

func (m *memStore) SetFSM(_ context.Context, u int64, f FSM) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.fsm[u] = f
	return nil
}
func (m *memStore) FSM(_ context.Context, u int64) (FSM, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.fsm[u], nil
}
func (m *memStore) ClearFSM(_ context.Context, u int64) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	delete(m.fsm, u)
	return nil
}
func (m *memStore) SetSearch(_ context.Context, u int64, st SearchState) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.q[u] = st
	return nil
}
func (m *memStore) Search(_ context.Context, u int64) (SearchState, bool, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	st, ok := m.q[u]
	return st, ok && st.ID != "", nil
}
func (m *memStore) SetDub(_ context.Context, u, title int64, available, subscribed bool) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.dub[fmt.Sprintf("%d:%d", u, title)] = dubFlags(available, subscribed)
	return nil
}
func (m *memStore) Dub(_ context.Context, u, title int64) (bool, bool, bool, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	v, ok := m.dub[fmt.Sprintf("%d:%d", u, title)]
	if !ok {
		return false, false, false, nil
	}
	return v[:1] == "1", v[1:] == "1", true, nil
}
func (m *memStore) SetCursor(_ context.Context, u int64, view string, page int, c string) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.cur[fmt.Sprintf("%d:%s:%d", u, view, page)] = c
	return nil
}
func (m *memStore) Cursor(_ context.Context, u int64, view string, page int) (string, bool, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	c, ok := m.cur[fmt.Sprintf("%d:%s:%d", u, view, page)]
	return c, ok, nil
}
