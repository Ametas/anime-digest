package spa

import (
	"context"
	"fmt"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/redis/go-redis/v9"
)

// Store — то, что экран хранит между апдейтами: живое сообщение чата и кеш постеров.
type Store interface {
	Live(ctx context.Context, chat int64) (Ref, error)
	SetLive(ctx context.Context, chat int64, ref Ref) error

	// file_id постера в Telegram привязан к боту; «плохой» постер (Telegram не смог загрузить) не пробуем снова.
	FileID(ctx context.Context, titleID int64) (string, error)
	SetFileID(ctx context.Context, titleID int64, fileID string) error
	PosterBad(ctx context.Context, titleID int64) (bool, error)
	MarkPosterBad(ctx context.Context, titleID int64) error
}

const (
	// Живое сообщение помним неделю: старше Telegram всё равно не даёт править сообщение бота пользователю надёжно.
	liveTTL      = 7 * 24 * time.Hour
	badPosterTTL = 6 * time.Hour
)

// RedisStore — реализация на Redis. Prefix отделяет ключи бота (например, `diary:`).
type RedisStore struct {
	C      redis.Cmdable
	Prefix string
}

func (r RedisStore) get(ctx context.Context, key string) (string, bool, error) {
	v, err := r.C.Get(ctx, key).Result()
	if err == redis.Nil {
		return "", false, nil
	}
	return v, err == nil, err
}

func (r RedisStore) Live(ctx context.Context, chat int64) (Ref, error) {
	v, ok, err := r.get(ctx, fmt.Sprintf("%sspa:live:%d", r.Prefix, chat))
	if !ok {
		return Ref{}, err
	}
	idStr, kind, _ := strings.Cut(v, "|")
	id, _ := strconv.Atoi(idStr)
	return Ref{ID: id, Photo: kind == "1", Rich: kind == "2"}, nil
}

func (r RedisStore) SetLive(ctx context.Context, chat int64, ref Ref) error {
	kind := "0" // текст
	switch {
	case ref.Photo:
		kind = "1"
	case ref.Rich:
		kind = "2"
	}
	return r.C.Set(ctx, fmt.Sprintf("%sspa:live:%d", r.Prefix, chat), fmt.Sprintf("%d|%s", ref.ID, kind), liveTTL).Err()
}

func (r RedisStore) FileID(ctx context.Context, id int64) (string, error) {
	v, _, err := r.get(ctx, fmt.Sprintf("%sfid:%d", r.Prefix, id))
	return v, err
}

func (r RedisStore) SetFileID(ctx context.Context, id int64, fileID string) error {
	return r.C.Set(ctx, fmt.Sprintf("%sfid:%d", r.Prefix, id), fileID, 0).Err()
}

func (r RedisStore) PosterBad(ctx context.Context, id int64) (bool, error) {
	_, ok, err := r.get(ctx, fmt.Sprintf("%sbadposter:%d", r.Prefix, id))
	return ok, err
}

func (r RedisStore) MarkPosterBad(ctx context.Context, id int64) error {
	return r.C.Set(ctx, fmt.Sprintf("%sbadposter:%d", r.Prefix, id), 1, badPosterTTL).Err()
}

// MemStore — в памяти, для тестов.
type MemStore struct {
	mu   sync.Mutex
	live map[int64]Ref
	fid  map[int64]string
	bad  map[int64]bool
}

func NewMemStore() *MemStore {
	return &MemStore{live: map[int64]Ref{}, fid: map[int64]string{}, bad: map[int64]bool{}}
}

func (m *MemStore) Live(_ context.Context, chat int64) (Ref, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.live[chat], nil
}
func (m *MemStore) SetLive(_ context.Context, chat int64, ref Ref) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.live[chat] = ref
	return nil
}
func (m *MemStore) FileID(_ context.Context, id int64) (string, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.fid[id], nil
}
func (m *MemStore) SetFileID(_ context.Context, id int64, f string) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.fid[id] = f
	return nil
}
func (m *MemStore) PosterBad(_ context.Context, id int64) (bool, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.bad[id], nil
}
func (m *MemStore) MarkPosterBad(_ context.Context, id int64) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.bad[id] = true
	return nil
}
