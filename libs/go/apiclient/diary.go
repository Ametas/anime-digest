package apiclient

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"

	openapi_types "github.com/oapi-codegen/runtime/types"
)

// Optional — поле PATCH с тремя состояниями: не задано (в тело не попадает), значение, «очистить» (null).
// Сгенерированный PatchEntry для PATCH непригоден: незаданные поля он сериализует как null, а null у rating и note
// значит «очистить». Боты меняют записи только через [EntryPatch].
type Optional[T any] struct {
	set bool
	val *T
}

// Value — задать значение.
func Value[T any](v T) Optional[T] { return Optional[T]{set: true, val: &v} }

// Clear — очистить поле на сервере (в тело уйдёт null).
func Clear[T any]() Optional[T] { return Optional[T]{set: true} }

// inMedia — раздел для запроса: аниме — значение по умолчанию, его не пишем.
func inMedia[T ~string](m MediaType) *T {
	if m == MediaTypeManga {
		v := T(m)
		return &v
	}
	return nil
}

// EntryPatch — изменение записи дневника абсолютными значениями. Нулевое значение поля = «не менять».
type EntryPatch struct {
	Status   *Status
	Progress *int32
	// Volumes — тома манги (главы — Progress).
	Volumes *int32
	Rating  Optional[int32]
	Note    Optional[string]
}

// MarshalJSON пишет только заданные поля.
func (p EntryPatch) MarshalJSON() ([]byte, error) {
	m := map[string]any{}
	if p.Status != nil {
		m["status"] = *p.Status
	}
	if p.Progress != nil {
		m["progress"] = *p.Progress
	}
	if p.Volumes != nil {
		m["progress_volumes"] = *p.Volumes
	}
	if p.Rating.set {
		m["rating"] = p.Rating.val
	}
	if p.Note.set {
		m["note"] = p.Note.val
	}
	return json.Marshal(m)
}

// SearchSources — источники, доступные пользователю для живого поиска (допущенные политикой), и источник по умолчанию.
func (h *Hub) SearchSources(ctx context.Context) (*SourceList, error) {
	r, err := h.c.ListSearchSourcesWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[SourceList](r.Body, r.StatusCode())
}

// SearchSource — поиск по названию. Пустой source — где искать, решает API: каталог, а если там пусто, источник по умолчанию. Сбой источника приходит как `200` со статусом в теле, а не ошибкой.
// group включает режим «по франшизам»: у источников без ключа франшизы в результатах строки одной франшизы склеиваются на стороне API.
func (h *Hub) SearchSource(ctx context.Context, media MediaType, source, q string, page, limit int64, group bool) (*SourceSearchPage, error) {
	p := &SearchSourceParams{Q: q, Page: &page, Limit: &limit, Media: inMedia[SearchSourceParamsMedia](media)}
	if source != "" {
		p.Source = &source
	}
	if group {
		p.Group = &group
	}
	r, err := h.c.SearchSourceWithResponse(ctx, p)
	if err != nil {
		return nil, err
	}
	return decode[SourceSearchPage](r.Body, r.StatusCode())
}

// SourceFranchise — состав франшизы тайтла источника (сезоны, фильмы, спешлы в порядке выхода). Сбой источника приходит как `200` со статусом в теле.
func (h *Hub) SourceFranchise(ctx context.Context, source, externalID string, page, limit int64) (*FranchisePage, error) {
	r, err := h.c.GetSourceFranchiseWithResponse(ctx, &GetSourceFranchiseParams{Source: source, ExternalId: externalID, Page: &page, Limit: &limit})
	if err != nil {
		return nil, err
	}
	return decode[FranchisePage](r.Body, r.StatusCode())
}

func (h *Hub) Title(ctx context.Context, id int64) (*TitleCard, error) {
	r, err := h.c.GetTitleWithResponse(ctx, id)
	if err != nil {
		return nil, err
	}
	return decode[TitleCard](r.Body, r.StatusCode())
}

// DiarySummary — счётчики и лимит раздела.
func (h *Hub) DiarySummary(ctx context.Context, media MediaType) (*Summary, error) {
	r, err := h.c.DiarySummaryWithResponse(ctx, &DiarySummaryParams{Media: inMedia[DiarySummaryParamsMedia](media)})
	if err != nil {
		return nil, err
	}
	return decode[Summary](r.Body, r.StatusCode())
}

// DiaryList — страница записей. status == nil — все статусы; cursor пустой — первая страница.
func (h *Hub) DiaryList(ctx context.Context, media MediaType, status *Status, sort Sort, genre, rating int64, cursor string, limit int64) (*EntryPage, error) {
	p := &ListDiaryEntriesParams{Status: status, Sort: &sort, Limit: &limit, Media: inMedia[ListDiaryEntriesParamsMedia](media)}
	if rating > 0 {
		r := int32(rating)
		p.Rating = &r
	}
	if genre > 0 {
		p.GenreId = &genre
	}
	if cursor != "" {
		p.Cursor = &cursor
	}
	r, err := h.c.ListDiaryEntriesWithResponse(ctx, p)
	if err != nil {
		return nil, err
	}
	return decode[EntryPage](r.Body, r.StatusCode())
}

// DiaryGroups — страница списка, сгруппированного по франшизам: франшиза с двумя и более записями пользователя — одна строка, остальные записи — обычные.
func (h *Hub) DiaryGroups(ctx context.Context, status *Status, sort Sort, genre, rating int64, cursor string, limit int64) (*GroupedPage, error) {
	p := &ListDiaryGroupsParams{Status: status, Sort: &sort, Limit: &limit}
	if rating > 0 {
		r := int32(rating)
		p.Rating = &r
	}
	if genre > 0 {
		p.GenreId = &genre
	}
	if cursor != "" {
		p.Cursor = &cursor
	}
	r, err := h.c.ListDiaryGroupsWithResponse(ctx, p)
	if err != nil {
		return nil, err
	}
	return decode[GroupedPage](r.Body, r.StatusCode())
}

// DiaryListView — вид списка, который помнит API: вкладка, сортировка, жанр.
func (h *Hub) DiaryListView(ctx context.Context) (*ListView, error) {
	r, err := h.c.GetDiaryListViewWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[ListView](r.Body, r.StatusCode())
}

// DiarySetListView запоминает вид списка целиком (nil в Status и GenreId — «все»).
func (h *Hub) DiarySetListView(ctx context.Context, v ListView) (*ListView, error) {
	r, err := h.c.PutDiaryListViewWithResponse(ctx, v)
	if err != nil {
		return nil, err
	}
	return decode[ListView](r.Body, r.StatusCode())
}

// DiaryFacets — жанры для фильтров списка и сколько тайтлов в каждом (с учётом статуса); выбранный жанр (genre > 0) присутствует всегда.
func (h *Hub) DiaryFacets(ctx context.Context, media MediaType, status *Status, genre int64) (*DiaryFacets, error) {
	p := &GetDiaryFacetsParams{Status: status, Media: inMedia[GetDiaryFacetsParamsMedia](media)}
	if genre > 0 {
		p.GenreId = &genre
	}
	r, err := h.c.GetDiaryFacetsWithResponse(ctx, p)
	if err != nil {
		return nil, err
	}
	return decode[DiaryFacets](r.Body, r.StatusCode())
}

// DiaryFranchise — записи пользователя в одной франшизе каталога в порядке выхода. Нет франшизы или записей: IsCode(err, "not_found").
func (h *Hub) DiaryFranchise(ctx context.Context, id int64) (*FranchiseView, error) {
	r, err := h.c.GetDiaryFranchiseWithResponse(ctx, id, nil)
	if err != nil {
		return nil, err
	}
	return decode[FranchiseView](r.Body, r.StatusCode())
}

// DiaryAddFranchise добавляет в дневник весь состав франшизы каталога (тайтлы, которых там нет). status == nil — «в планах».
// Лимит тарифа не ошибка: останавливается с LimitReached. Нет франшизы или источника, знающего её: IsCode(err, "not_found"); источников с франшизами нет: IsCode(err, "conflict").
func (h *Hub) DiaryAddFranchise(ctx context.Context, id int64, status *Status) (*AddAllResult, error) {
	r, err := h.c.AddDiaryFranchiseWithResponse(ctx, id, AddAll{Status: status})
	if err != nil {
		return nil, err
	}
	return decode[AddAllResult](r.Body, r.StatusCode())
}

// DiaryAddFranchiseFromSource добавляет в дневник состав франшизы, найденной в поиске по источнику (карточка франшизы в поиске; в каталоге её может не быть).
// status == nil — «в планах». Фильтр «только основная история» берётся из настройки пользователя. Ошибки: как у DiaryAddFranchise.
func (h *Hub) DiaryAddFranchiseFromSource(ctx context.Context, source, externalID string, status *Status) (*AddAllResult, error) {
	r, err := h.c.AddDiaryFranchiseFromSourceWithResponse(ctx, AddFromSourceFranchise{Source: source, ExternalId: externalID, Status: status})
	if err != nil {
		return nil, err
	}
	return decode[AddAllResult](r.Body, r.StatusCode())
}

// EntryNeighbors — соседи записи по франшизе (кнопки «Пред» и «След»): только записи пользователя, в порядке выхода.
func (h *Hub) EntryNeighbors(ctx context.Context, titleID int64) (*EntryNeighbors, error) {
	r, err := h.c.GetEntryNeighborsWithResponse(ctx, titleID)
	if err != nil {
		return nil, err
	}
	return decode[EntryNeighbors](r.Body, r.StatusCode())
}

// DiaryAdd добавляет тайтл. Лимит тарифа: IsCode(err, "limit_exceeded").
func (h *Hub) DiaryAdd(ctx context.Context, req CreateEntry) (*CreateResult, error) {
	r, err := h.c.CreateDiaryEntryWithResponse(ctx, req)
	if err != nil {
		return nil, err
	}
	return decode[CreateResult](r.Body, r.StatusCode())
}

// SourceTitle — карточка результата живого поиска (в БД ничего не пишется).
func (h *Hub) SourceTitle(ctx context.Context, media MediaType, source, externalID string) (*SourceCard, error) {
	r, err := h.c.GetSourceTitleWithResponse(ctx, source, externalID, &GetSourceTitleParams{Media: inMedia[GetSourceTitleParamsMedia](media)})
	if err != nil {
		return nil, err
	}
	return decode[SourceCard](r.Body, r.StatusCode())
}

// DiaryAddFromSource добавляет в дневник результат живого поиска: тайтл сопоставляется с каталогом без дублей или создаётся из данных источника.
func (h *Hub) DiaryAddFromSource(ctx context.Context, req AddFromSource) (*CreateResult, error) {
	r, err := h.c.CreateDiaryEntryFromSourceWithResponse(ctx, req)
	if err != nil {
		return nil, err
	}
	return decode[CreateResult](r.Body, r.StatusCode())
}

// DubSubscriptions — мои подписки на выход русской озвучки. Функция выключена — ошибка с кодом `not_found`.
func (h *Hub) DubSubscriptions(ctx context.Context) (*DubSubscriptions, error) {
	r, err := h.c.ListDubSubscriptionsWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[DubSubscriptions](r.Body, r.StatusCode())
}

// DubSubscribe подписывает на озвучку тайтла (идемпотентно). Лимит тарифа: IsCode(err, "limit_exceeded"); у тайтла нет озвучки: IsCode(err, "conflict").
func (h *Hub) DubSubscribe(ctx context.Context, titleID int64) (*DubSubscribeResult, error) {
	r, err := h.c.SubscribeDubWithResponse(ctx, titleID)
	if err != nil {
		return nil, err
	}
	return decode[DubSubscribeResult](r.Body, r.StatusCode())
}

// DubUnsubscribe отписывает от озвучки тайтла (идемпотентно).
func (h *Hub) DubUnsubscribe(ctx context.Context, titleID int64) error {
	r, err := h.c.UnsubscribeDubWithResponse(ctx, titleID)
	if err != nil {
		return err
	}
	return noContent(r.Body, r.StatusCode())
}

func (h *Hub) DiaryEntry(ctx context.Context, titleID int64) (*Entry, error) {
	r, err := h.c.GetDiaryEntryWithResponse(ctx, titleID)
	if err != nil {
		return nil, err
	}
	return decode[Entry](r.Body, r.StatusCode())
}

// AnswerMangaInvite отвечает маскоту, который зовёт в мангу после аниме: согласие добавляет её в дневник.
func (h *Hub) AnswerMangaInvite(ctx context.Context, animeID int64, answer InviteAnswer) (*InviteAnswered, error) {
	r, err := h.c.AnswerMangaInviteWithResponse(ctx, animeID, AnswerInvite{Answer: answer})
	if err != nil {
		return nil, err
	}
	return decode[InviteAnswered](r.Body, r.StatusCode())
}

// MarkKnownRead отмечает прочитанными главы, знакомые по аниме.
func (h *Hub) MarkKnownRead(ctx context.Context, titleID int64) (*Entry, error) {
	r, err := h.c.MarkKnownReadWithResponse(ctx, titleID)
	if err != nil {
		return nil, err
	}
	return decode[Entry](r.Body, r.StatusCode())
}

// DiaryPatch меняет запись абсолютными значениями; повтор той же операции безопасен.
func (h *Hub) DiaryPatch(ctx context.Context, titleID int64, p EntryPatch) (*Entry, error) {
	body, err := json.Marshal(p)
	if err != nil {
		return nil, fmt.Errorf("encode patch: %w", err)
	}
	r, err := h.c.PatchDiaryEntryWithBodyWithResponse(ctx, titleID, "application/json", bytes.NewReader(body))
	if err != nil {
		return nil, err
	}
	return decode[Entry](r.Body, r.StatusCode())
}

func (h *Hub) DiaryDelete(ctx context.Context, titleID int64) error {
	r, err := h.c.DeleteDiaryEntryWithResponse(ctx, titleID)
	if err != nil {
		return err
	}
	return noContent(r.Body, r.StatusCode())
}

// DiaryStats — статистика за период (All, Year или Month).
func (h *Hub) DiaryStats(ctx context.Context, media MediaType, period Period) (*Stats, error) {
	r, err := h.c.DiaryStatsWithResponse(ctx, &DiaryStatsParams{Period: &period, Media: inMedia[DiaryStatsParamsMedia](media)})
	if err != nil {
		return nil, err
	}
	return decode[Stats](r.Body, r.StatusCode())
}

func (h *Hub) DiarySettings(ctx context.Context) (*DiarySettings, error) {
	r, err := h.c.GetDiarySettingsWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[DiarySettings](r.Body, r.StatusCode())
}

// DiarySetSettings заменяет настройки модуля (абсолютные значения: повтор безопасен). Необязательные поля (GroupFranchises, PreferredSource)
// не меняются, если не заданы; пустая строка в PreferredSource сбрасывает источник на общий приоритет.
func (h *Hub) DiarySetSettings(ctx context.Context, req PutDiarySettings) (*DiarySettings, error) {
	r, err := h.c.PutDiarySettingsWithResponse(ctx, req)
	if err != nil {
		return nil, err
	}
	return decode[DiarySettings](r.Body, r.StatusCode())
}

// ImportStart запускает импорт публичного списка из источника source (`shikimori`, `kitsu`; работу делает воркер, ответ приходит сразу).
// Нет флага тарифа: IsCode(err, "feature_disabled"); уже идёт другой импорт: IsCode(err, "conflict").
func (h *Hub) ImportStart(ctx context.Context, media MediaType, source, username string) (*ImportJob, error) {
	r, err := h.c.StartDiaryImportWithResponse(ctx, StartImport{Source: source, Username: username, Media: inMedia[MediaType](media)})
	if err != nil {
		return nil, err
	}
	return decode[ImportJob](r.Body, r.StatusCode())
}

// ImportStartFile запускает импорт из файла, который пользователь выгрузил сам (MyAnimeList XML, обычный или gzip). Нечитаемый файл — не
// ошибка запроса: задача приходит со статусом `failed` и кодом в Error (`file_not_mal_xml`, `file_not_anime`, `file_too_big`, `empty_list`).
// Остальное как у ImportStart: IsCode(err, "feature_disabled"), IsCode(err, "conflict"); больше 20 МБ — ошибка со статусом 413.
func (h *Hub) ImportStartFile(ctx context.Context, name string, body io.Reader) (*ImportJob, error) {
	var params StartDiaryImportFileParams
	if name != "" {
		params.Name = &name
	}
	r, err := h.c.StartDiaryImportFileWithBodyWithResponse(ctx, &params, "application/octet-stream", body)
	if err != nil {
		return nil, err
	}
	return decode[ImportJob](r.Body, r.StatusCode())
}

// ImportGet — задача импорта и её счётчики; id — строка UUID.
func (h *Hub) ImportGet(ctx context.Context, id string) (*ImportJob, error) {
	var u openapi_types.UUID
	if err := u.UnmarshalText([]byte(id)); err != nil {
		return nil, fmt.Errorf("bad import id: %w", err)
	}
	r, err := h.c.GetDiaryImportWithResponse(ctx, u)
	if err != nil {
		return nil, err
	}
	return decode[ImportJob](r.Body, r.StatusCode())
}

// ImportActive — активная задача пользователя; nil, если её нет.
func (h *Hub) ImportActive(ctx context.Context) (*ImportJob, error) {
	r, err := h.c.ActiveDiaryImportWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	a, err := decode[ActiveImport](r.Body, r.StatusCode())
	if err != nil {
		return nil, err
	}
	return a.Job, nil
}

// TitleSetSource выбирает источник данных для одного тайтла (пустой код сбрасывает выбор). В ответе — предложение применить выбор ко всей
// франшизе (nil, если предлагать нечего). Недопущенный источник и скрытый тайтл: IsCode(err, "not_found").
func (h *Hub) TitleSetSource(ctx context.Context, titleID int64, source string) (*TitleSourceResult, error) {
	var src *string
	if source != "" {
		src = &source
	}
	r, err := h.c.PutTitleSourceWithResponse(ctx, titleID, PutTitleSource{Source: src})
	if err != nil {
		return nil, err
	}
	return decode[TitleSourceResult](r.Body, r.StatusCode())
}

// FranchiseSetSource применяет источник ко всей франшизе (после согласия человека на предложение из TitleSetSource); пустой код сбрасывает выбор.
func (h *Hub) FranchiseSetSource(ctx context.Context, franchiseID int64, source string) (*FranchiseSourceResult, error) {
	var src *string
	if source != "" {
		src = &source
	}
	r, err := h.c.PutFranchiseSourceWithResponse(ctx, franchiseID, PutTitleSource{Source: src})
	if err != nil {
		return nil, err
	}
	return decode[FranchiseSourceResult](r.Body, r.StatusCode())
}
