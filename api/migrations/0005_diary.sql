-- diary: «Дневник просмотра», первый модуль на схеме.
-- Бизнес-правила (автозавершение на последней серии, planned → watching и т.п.) живут в слое сервисов API.
-- В БД только целостность.

create schema if not exists diary;

create table if not exists diary.entries (
    id           bigint generated always as identity primary key,
    user_id      bigint      not null references hub.users (id) on delete cascade,
    title_id     bigint      not null references catalog.titles (id) on delete restrict,
    status       text        not null
                 constraint entries_status_check
                 check (status in ('planned', 'watching', 'completed', 'on_hold', 'dropped')),
    progress     integer     not null default 0 constraint entries_progress_check check (progress >= 0),
    rating       smallint constraint entries_rating_check check (rating between 1 and 10),
    note         text constraint entries_note_check check (char_length(note) <= 1000),
    rewatch_count integer    not null default 0 constraint entries_rewatch_count_check check (rewatch_count >= 0),
    started_at   timestamptz,
    finished_at  timestamptz,
    created_at   timestamptz not null default now(),
    updated_at   timestamptz not null default now(),
    constraint entries_user_id_title_id_key unique (user_id, title_id),
    constraint entries_dates_check check (started_at is null or finished_at is null or finished_at >= started_at)
);
-- Основной экран списка.
create index if not exists entries_user_status_updated_idx on diary.entries (user_id, status, updated_at desc);
-- Нужен для быстрой проверки RESTRICT при удалении тайтла.
create index if not exists entries_title_id_idx on diary.entries (title_id);

-- Журнал изменений для статистики по периодам.
create table if not exists diary.events (
    id         bigint generated always as identity primary key,
    user_id    bigint      not null references hub.users (id) on delete cascade,
    title_id   bigint      not null references catalog.titles (id) on delete restrict,
    kind       text        not null
               constraint events_kind_check
               check (kind in ('added', 'status', 'progress', 'rating', 'note', 'removed')),
    payload    jsonb       not null default '{}'::jsonb,
    created_at timestamptz not null default now()
);
create index if not exists events_user_created_idx on diary.events (user_id, created_at desc);
create index if not exists events_title_id_idx on diary.events (title_id);

create table if not exists diary.settings (
    user_id             bigint primary key references hub.users (id) on delete cascade,
    list_public         boolean     not null default false,
    notify_new_episodes boolean     not null default false,
    updated_at          timestamptz not null default now()
);

-- Задачи импорта списка из внешнего сервиса. id — uuid, потому что отдаётся наружу.
create table if not exists diary.import_jobs (
    id                uuid        primary key default gen_random_uuid(),
    user_id           bigint      not null references hub.users (id) on delete cascade,
    source            text        not null constraint import_jobs_source_check check (source in ('shikimori', 'mal')),
    external_username text        not null,
    status            text        not null default 'queued'
                      constraint import_jobs_status_check check (status in ('queued', 'running', 'done', 'failed')),
    total             integer     not null default 0 constraint import_jobs_total_check check (total >= 0),
    processed         integer     not null default 0 constraint import_jobs_processed_check check (processed >= 0),
    added             integer     not null default 0 constraint import_jobs_added_check check (added >= 0),
    skipped           integer     not null default 0 constraint import_jobs_skipped_check check (skipped >= 0),
    not_found         integer     not null default 0 constraint import_jobs_not_found_check check (not_found >= 0),
    error             text,
    created_at        timestamptz not null default now(),
    updated_at        timestamptz not null default now(),
    finished_at       timestamptz
);
-- Активные задачи (очередь воркера) и проверка «нет ли у пользователя активной задачи».
create index if not exists import_jobs_active_idx on diary.import_jobs (created_at) where status in ('queued', 'running');
create index if not exists import_jobs_user_id_idx on diary.import_jobs (user_id);

drop trigger if exists entries_touch on diary.entries;
create trigger entries_touch before update on diary.entries
    for each row execute function hub.touch_updated_at();
drop trigger if exists settings_touch on diary.settings;
create trigger settings_touch before update on diary.settings
    for each row execute function hub.touch_updated_at();
drop trigger if exists import_jobs_touch on diary.import_jobs;
create trigger import_jobs_touch before update on diary.import_jobs
    for each row execute function hub.touch_updated_at();
