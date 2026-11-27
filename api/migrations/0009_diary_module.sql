-- Модуль «Дневник просмотра» (docs/diary-design.md). Минимальные изменения схемы; правила остаются в Rust.

-- ---------- catalog ----------

-- Популярность для ранжирования поиска: число пользователей Shikimori, у которых тайтл в списках (сумма rates_statuses_stats).
alter table catalog.titles add column if not exists members integer not null default 0
    constraint titles_members_check check (members >= 0);

-- Тайтлы без деталей (synced_at is null) ждут воркера; индекс для очереди деталей.
create index if not exists titles_unsynced_idx on catalog.titles (id) where synced_at is null;

-- Нормализованное имя для поиска: регистр и ё/е. Запрос нормализуется так же в сервисном слое (одна функция в Rust).
alter table catalog.title_names add column if not exists name_norm text
    generated always as (replace(lower(name), 'ё', 'е')) stored;
create index if not exists title_names_name_norm_trgm_idx on catalog.title_names using gin (name_norm gin_trgm_ops);

-- Курсоры фоновых задач каталога (обход популярного, и т.п.): переживают перезапуск воркера.
create table if not exists catalog.sync_state (
    key        text        primary key,
    value      jsonb       not null default '{}'::jsonb,
    updated_at  timestamptz not null default now()
);

-- ---------- diary: журнал ----------

-- Статистика «за год» проверяет, было ли по записи действие в журнале за период: (пользователь, тайтл, время).
create index if not exists events_user_title_created_idx on diary.events (user_id, title_id, created_at);

-- ---------- diary: импорт ----------

alter table diary.import_jobs add column if not exists skipped_adult integer not null default 0
    constraint import_jobs_skipped_adult_check check (skipped_adult >= 0);
alter table diary.import_jobs add column if not exists over_limit integer not null default 0
    constraint import_jobs_over_limit_check check (over_limit >= 0);
-- Список пользователя уже скачан в import_items: возобновление после падения не качает его заново.
alter table diary.import_jobs add column if not exists list_loaded boolean not null default false;
-- Аренда задачи воркером: упавший воркер перестаёт её продлевать, другой подхватывает после locked_until.
alter table diary.import_jobs add column if not exists locked_until timestamptz;
alter table diary.import_jobs add column if not exists attempts integer not null default 0
    constraint import_jobs_attempts_check check (attempts >= 0);

-- Не больше одной активной задачи на пользователя (гарантия на уровне БД, API отвечает понятной ошибкой).
create unique index if not exists import_jobs_one_active_per_user
    on diary.import_jobs (user_id) where status in ('queued', 'running');

-- Снимок списка пользователя во внешнем сервисе. Обработка идёт по строкам `pending`; результат строки и счётчики задачи
-- меняются в одной транзакции, поэтому повторный запуск после падения не создаёт дублей и не теряет прогресс.
create table if not exists diary.import_items (
    job_id       uuid     not null references diary.import_jobs (id) on delete cascade,
    shikimori_id bigint   not null,
    status       text     not null
                 constraint import_items_status_check
                 check (status in ('planned', 'watching', 'completed', 'on_hold', 'dropped')),
    progress     integer  not null default 0 constraint import_items_progress_check check (progress >= 0),
    rating       smallint constraint import_items_rating_check check (rating between 1 and 10),
    note         text,
    state        text     not null default 'pending'
                 constraint import_items_state_check
                 check (state in ('pending', 'added', 'exists', 'adult', 'not_found', 'over_limit')),
    primary key (job_id, shikimori_id)
);
create index if not exists import_items_pending_idx on diary.import_items (job_id) where state = 'pending';
