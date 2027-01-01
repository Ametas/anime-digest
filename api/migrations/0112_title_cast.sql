-- Кто из сэйю озвучил героя именно в этом аниме (`docs/characters.md`): герой длинной франшизы менял голос, а `character_voices` знает его всех сразу.
-- Состав тайтла как его дал источник (Annict). Имена храним, чтобы пересчитать `title_voices`, когда озвучка героя узнана позже состава.
create table if not exists catalog.title_cast (
    title_id       bigint   not null references catalog.titles (id) on delete cascade,
    rank           smallint not null constraint title_cast_rank_check check (rank >= 0),
    character_name text     not null,
    person_name    text     not null,
    person_name_en text,
    primary key (title_id, rank)
);

-- когда спрашивали состав: «источник такого тайтла не знает» тоже ответ
create table if not exists catalog.title_cast_state (
    title_id   bigint      primary key references catalog.titles (id) on delete cascade,
    checked_at timestamptz not null default now()
);

-- подтверждённая озвучка героя в тайтле; строк нет — не знаем, показываем все голоса героя
create table if not exists catalog.title_voices (
    title_id     bigint not null references catalog.titles (id) on delete cascade,
    character_id bigint not null references catalog.characters (id) on delete cascade,
    person_id    bigint not null references catalog.people (id) on delete cascade,
    primary key (title_id, character_id, person_id)
);
create index if not exists title_voices_character_idx on catalog.title_voices (character_id);
create index if not exists title_voices_person_idx on catalog.title_voices (person_id);
