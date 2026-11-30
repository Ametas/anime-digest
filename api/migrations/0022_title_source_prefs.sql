-- Источник данных конкретного тайтла у конкретного пользователя (карточка: «Изм.» у подписи источника). Перекрывает общий выбор
-- `diary.settings.preferred_source` только для этого тайтла; нет строки — действует общий выбор, нет и его — общий приоритет каталога.
-- Допустимость источника проверяет API (допущен и включён), в БД — только форма. Идемпотентно.
create table if not exists diary.title_source_prefs (
    user_id    bigint      not null references hub.users (id) on delete cascade,
    title_id   bigint      not null references catalog.titles (id) on delete cascade,
    source     text        not null constraint title_source_prefs_source_check check (source ~ '^[a-z][a-z0-9_]{0,31}$'),
    updated_at timestamptz not null default now(),
    primary key (user_id, title_id)
);
create index if not exists title_source_prefs_title_id_idx on diary.title_source_prefs (title_id);
