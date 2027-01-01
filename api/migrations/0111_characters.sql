-- Главные герои аниме и их сэйю (`docs/characters.md`). Заполняет воркер (`jobs/catalog/characters.rs`).
create table if not exists catalog.characters (
    id          bigint generated always as identity primary key,
    provider    text        not null references catalog.providers (code),
    external_id text        not null,
    -- латиницей
    name        text        not null,
    name_ru     text,
    name_ja     text,
    poster_url  text,
    -- по-русски, часто со спойлерами: показываем только по нажатию
    description text,
    -- когда узнавали описание и озвучку; пусто — ещё не спрашивали
    checked_at  timestamptz,
    constraint characters_external_key unique (provider, external_id)
);

create table if not exists catalog.people (
    id          bigint generated always as identity primary key,
    provider    text        not null references catalog.providers (code),
    external_id text        not null,
    name        text        not null,
    name_ru     text,
    name_ja     text,
    poster_url  text,
    constraint people_external_key unique (provider, external_id)
);

create table if not exists catalog.title_characters (
    title_id     bigint   not null references catalog.titles (id) on delete cascade,
    character_id bigint   not null references catalog.characters (id) on delete cascade,
    rank         smallint not null constraint title_characters_rank_check check (rank >= 0),
    primary key (title_id, character_id)
);
create index if not exists title_characters_character_idx on catalog.title_characters (character_id);

-- японская озвучка; несколько человек у героя — обычно взрослый и детский голос
create table if not exists catalog.character_voices (
    character_id bigint   not null references catalog.characters (id) on delete cascade,
    person_id    bigint   not null references catalog.people (id) on delete cascade,
    rank         smallint not null constraint character_voices_rank_check check (rank >= 0),
    primary key (character_id, person_id)
);
create index if not exists character_voices_person_idx on catalog.character_voices (person_id);

-- когда спрашивали героев тайтла: пустой список тоже ответ, заново его не запрашиваем
create table if not exists catalog.title_characters_state (
    title_id   bigint      primary key references catalog.titles (id) on delete cascade,
    checked_at timestamptz not null default now()
);
