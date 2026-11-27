package main

import (
	"context"
	"fmt"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/redis/go-redis/v9"
)

// Состояние диалога (FSM). Всё остальное в боте без состояния. Лежит в Redis с TTL ~10 минут и переживает рестарт бота.
const (
	fsmSearch = "search" // ждём текст поиска
	fsmNote   = "note"   // ждём текст заметки (TitleID, Back)
	fsmNick   = "nick"   // ждём ник для импорта

	fsmTTL = 10 * time.Minute
	// Недавний поиск, курсоры страниц и кеш постеров живут дольше FSM.
	cacheTTL = time.Hour
	// Постер, который Telegram не смог загрузить, больше не пробуем несколько часов.
	badPosterTTL = 6 * time.Hour
)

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

// Store — хранилище бота: FSM, последний поиск, курсоры списков, кеш постеров. Ключи принадлежат этому боту.
type Store interface {
	SetFSM(ctx context.Context, user int64, f FSM) error
	FSM(ctx context.Context, user int64) (FSM, error)
	ClearFSM(ctx context.Context, user int64) error

	SetQuery(ctx context.Context, user int64, q string) error
	Query(ctx context.Context, user int64) (string, error)

	// Курсоры страниц списка: на странице N лежит курсор для её загрузки (в callback_data он не помещается).
	SetCursor(ctx context.Context, user int64, view string, page int, cursor string) error
	Cursor(ctx context.Context, user int64, view string, page int) (string, bool, error)

	// file_id постера в Telegram привязан к этому боту; «плохой» постер не пробуем снова.
	FileID(ctx context.Context, titleID int64) (string, error)
	SetFileID(ctx context.Context, titleID int64, fileID string) error
	PosterBad(ctx context.Context, titleID int64) (bool, error)
	MarkPosterBad(ctx context.Context, titleID int64) error
}

type redisStore struct{ c redis.Cmdable }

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

func (r redisStore) SetQuery(ctx context.Context, u int64, q string) error {
	return r.c.Set(ctx, fmt.Sprintf("diary:q:%d", u), q, cacheTTL).Err()
}

func (r redisStore) Query(ctx context.Context, u int64) (string, error) {
	v, _, err := r.get(ctx, fmt.Sprintf("diary:q:%d", u))
	return v, err
}

func (r redisStore) SetCursor(ctx context.Context, u int64, view string, page int, cursor string) error {
	return r.c.Set(ctx, fmt.Sprintf("diary:cur:%d:%s:%d", u, view, page), cursor, cacheTTL).Err()
}

func (r redisStore) Cursor(ctx context.Context, u int64, view string, page int) (string, bool, error) {
	return r.get(ctx, fmt.Sprintf("diary:cur:%d:%s:%d", u, view, page))
}

func (r redisStore) FileID(ctx context.Context, id int64) (string, error) {
	v, _, err := r.get(ctx, fmt.Sprintf("diary:fid:%d", id))
	return v, err
}

func (r redisStore) SetFileID(ctx context.Context, id int64, fileID string) error {
	return r.c.Set(ctx, fmt.Sprintf("diary:fid:%d", id), fileID, 0).Err()
}

func (r redisStore) PosterBad(ctx context.Context, id int64) (bool, error) {
	_, ok, err := r.get(ctx, fmt.Sprintf("diary:badposter:%d", id))
	return ok, err
}

func (r redisStore) MarkPosterBad(ctx context.Context, id int64) error {
	return r.c.Set(ctx, fmt.Sprintf("diary:badposter:%d", id), 1, badPosterTTL).Err()
}

// memStore — в памяти, для тестов.
type memStore struct {
	mu  sync.Mutex
	fsm map[int64]FSM
	q   map[int64]string
	cur map[string]string
	fid map[int64]string
	bad map[int64]bool
}

func newMemStore() *memStore {
	return &memStore{fsm: map[int64]FSM{}, q: map[int64]string{}, cur: map[string]string{}, fid: map[int64]string{}, bad: map[int64]bool{}}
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
func (m *memStore) SetQuery(_ context.Context, u int64, q string) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.q[u] = q
	return nil
}
func (m *memStore) Query(_ context.Context, u int64) (string, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.q[u], nil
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
func (m *memStore) FileID(_ context.Context, id int64) (string, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.fid[id], nil
}
func (m *memStore) SetFileID(_ context.Context, id int64, f string) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.fid[id] = f
	return nil
}
func (m *memStore) PosterBad(_ context.Context, id int64) (bool, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.bad[id], nil
}
func (m *memStore) MarkPosterBad(_ context.Context, id int64) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.bad[id] = true
	return nil
}
