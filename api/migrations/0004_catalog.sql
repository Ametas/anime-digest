-- catalog: общий каталог тайтлов. Принадлежит системе, пользовательских данных тут нет.
-- Тайтлы физически не удаляются, пока на них ссылаются записи пользователей (везде RESTRICT):
-- ненужные скрываются флагами is_hidden / is_adult.

create extension if not exists pg_trgm;

-- Защита от тихого сбоя поиска: в локали C триграммы не-ASCII символов пустые, и нечёткий поиск
-- по русским названиям ничего не находит без единой ошибки. Падаем сразу, на миграции.
do $$
begin
    if cardinality(show_trgm('аниме')) = 0 then
        raise exception
            'pg_trgm не видит кириллицу: база создана в локали % (lc_ctype). Создайте БД с UTF-8 локалью, например en_US.utf8 или C.utf8 (см. db/README.md).',
            (select datctype from pg_database where datname = current_database());
    end if;
end;
$$;

create schema if not exists catalog;

create table if not exists catalog.genres (
    id           bigint generated always as identity primary key,
    shikimori_id bigint  not null constraint genres_shikimori_id_key unique,
    name_ru      text    not null,
    name_en      text,
    is_adult     boolean not null default false
);

create table if not exists catalog.titles (
    id              bigint generated always as identity primary key,
    media_type      text        not null default 'anime'
                    constraint titles_media_type_check check (media_type in ('anime', 'manga', 'ranobe')),
    shikimori_id    bigint      not null,
    mal_id          bigint,
    anilist_id      bigint,
    name_ru         text,
    name_orig       text        not null,
    -- tv, movie, ova... Список источником задаётся, поэтому без CHECK.
    kind            text,
    release_status  text        not null
                    constraint titles_release_status_check check (release_status in ('anons', 'ongoing', 'released')),
    episodes_total  integer constraint titles_episodes_total_check check (episodes_total is null or episodes_total >= 0),
    episodes_aired  integer     not null default 0 constraint titles_episodes_aired_check check (episodes_aired >= 0),
    duration_min    integer constraint titles_duration_min_check check (duration_min is null or duration_min >= 0),
    aired_on        date,
    next_episode_at timestamptz,
    score           numeric(4, 2) constraint titles_score_check check (score is null or score between 0 and 10),
    description     text,
    poster_url      text,
    age_rating      text,
    -- Исключается из поиска и каталога.
    is_adult        boolean     not null default false,
    -- Ручное скрытие админом.
    is_hidden       boolean     not null default false,
    synced_at       timestamptz,
    created_at      timestamptz not null default now(),
    updated_at      timestamptz not null default now(),
    constraint titles_media_type_shikimori_id_key unique (media_type, shikimori_id)
);
create index if not exists titles_mal_id_idx on catalog.titles (mal_id) where mal_id is not null;
create index if not exists titles_anilist_id_idx on catalog.titles (anilist_id) where anilist_id is not null;
create index if not exists titles_next_episode_at_idx on catalog.titles (next_episode_at) where next_episode_at is not null;
create index if not exists titles_release_status_idx on catalog.titles (release_status);

-- Поисковые названия (основное, оригинальное, синонимы) отдельной таблицей.
create table if not exists catalog.title_names (
    id       bigint generated always as identity primary key,
    title_id bigint not null references catalog.titles (id) on delete cascade,
    name     text   not null,
    lang     text,
    kind     text   not null constraint title_names_kind_check check (kind in ('main', 'orig', 'synonym')),
    constraint title_names_title_id_name_key unique (title_id, name)
);
-- Нечёткий поиск с опечатками. Запрос обязан быть в форме `lower(name) % lower($1)` (или `lower(name) <% ...`),
-- иначе индекс не используется.
create index if not exists title_names_name_trgm_idx on catalog.title_names using gin (lower(name) gin_trgm_ops);

create table if not exists catalog.title_genres (
    title_id bigint not null references catalog.titles (id) on delete cascade,
    genre_id bigint not null references catalog.genres (id) on delete restrict,
    primary key (title_id, genre_id)
);
create index if not exists title_genres_genre_id_idx on catalog.title_genres (genre_id);

drop trigger if exists titles_touch on catalog.titles;
create trigger titles_touch before update on catalog.titles
    for each row execute function hub.touch_updated_at();
