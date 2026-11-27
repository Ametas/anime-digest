-- Каталог, не зависящий от источника (docs/catalog-providers-design.md). Идентификаторы `catalog.titles.id` и все внешние ключи на них НЕ меняются.
--
-- Миграция безопасна на непустой базе и идемпотентна (повторный прогон ничего не меняет):
--   * новые таблицы создаются пустыми вместе с индексами и заполняются `insert … select … on conflict do nothing`;
--   * у существующих больших таблиц (`titles`, `title_names`) только добавляются столбцы (метаданные, без перезаписи) и снимается `not null` с `shikimori_id`;
--     индексов на них не строится, поэтому долгих блокировок нет;
--   * `diary.import_items` небольшая и эфемерная (снимки списков импорта), её первичный ключ пересоздаётся.
-- Откатов нет: транзакция миграции откатывается целиком, а прежние столбцы не удаляются (их уберёт отдельная миграция после проверки в бою).

-- ---------- реестр источников ----------

create table if not exists catalog.providers (
    code text primary key constraint providers_code_check check (code ~ '^[a-z][a-z0-9_]{1,30}$'),
    name text not null
);
insert into catalog.providers (code, name) values
    ('shikimori', 'Shikimori'),
    ('anilist', 'AniList'),
    ('mal', 'MyAnimeList'),
    ('anilibria', 'AniLiberty')
on conflict (code) do nothing;

-- ---------- соответствие тайтлов и внешних id ----------

create table if not exists catalog.title_external_ids (
    id          bigint generated always as identity primary key,
    title_id    bigint      not null references catalog.titles (id) on delete cascade,
    provider    text        not null references catalog.providers (code),
    media_type  text        not null default 'anime'
                constraint title_external_ids_media_type_check check (media_type in ('anime', 'manga', 'ranobe')),
    external_id text        not null constraint title_external_ids_external_id_check check (external_id <> ''),
    -- Страница тайтла у провайдера (для нейтральных ссылок, см. дизайн §8).
    url         text,
    -- provider — пришло из записи самого провайдера; crossref — по перекрёстному id; manual — закрепил человек; legacy — перенесено при миграции.
    origin      text        not null default 'provider'
                constraint title_external_ids_origin_check check (origin in ('provider', 'crossref', 'manual', 'legacy')),
    created_at  timestamptz not null default now(),
    -- Один внешний тайтл — ровно в одном каноническом; у канонического не больше одного id на провайдера (иначе это ложная склейка).
    constraint title_external_ids_provider_ext_key unique (provider, media_type, external_id),
    constraint title_external_ids_title_provider_key unique (title_id, provider)
);

insert into catalog.title_external_ids (title_id, provider, media_type, external_id, origin)
select id, 'shikimori', media_type, shikimori_id::text, 'legacy' from catalog.titles where shikimori_id is not null
on conflict do nothing;
insert into catalog.title_external_ids (title_id, provider, media_type, external_id, origin)
select id, 'mal', media_type, mal_id::text, 'legacy' from catalog.titles where mal_id is not null
on conflict do nothing;
insert into catalog.title_external_ids (title_id, provider, media_type, external_id, origin)
select id, 'anilist', media_type, anilist_id::text, 'legacy' from catalog.titles where anilist_id is not null
on conflict do nothing;

-- ---------- последняя нормализованная запись каждого провайдера ----------

create table if not exists catalog.source_records (
    provider      text        not null references catalog.providers (code),
    media_type    text        not null default 'anime'
                  constraint source_records_media_type_check check (media_type in ('anime', 'manga', 'ranobe')),
    external_id   text        not null,
    -- null, пока запись в карантине и не привязана к тайтлу.
    title_id      bigint      references catalog.titles (id) on delete cascade,
    -- Нормализованная запись (не сырой ответ): потоковых ссылок и торрентов в ней нет по построению.
    payload       jsonb       not null,
    payload_hash  text        not null,
    fetched_at    timestamptz not null default now(),
    first_seen_at timestamptz not null default now(),
    primary key (provider, media_type, external_id)
);
create index if not exists source_records_title_id_idx on catalog.source_records (title_id) where title_id is not null;

-- Существующие тайтлы становятся записями Shikimori (из текущих значений), чтобы их можно было пересобрать без сети.
-- Названия и жанры собираются одним проходом по таблицам (а не подзапросом на строку): на 300 тыс. тайтлов это в разы быстрее.
-- Таблица `titles` при этом только читается: массовых обновлений и блокировок записи нет.
with names as (
    select title_id, jsonb_agg(jsonb_build_object('name', name, 'kind', kind, 'lang', lang) order by id) as j
    from catalog.title_names group by title_id
), genres as (
    select tg.title_id, jsonb_agg(jsonb_build_object('key', coalesce(g.shikimori_id::text, g.id::text),
                                                      'name_ru', g.name_ru, 'name_en', g.name_en) order by g.id) as j
    from catalog.title_genres tg join catalog.genres g on g.id = tg.genre_id group by tg.title_id
)
insert into catalog.source_records (provider, media_type, external_id, title_id, payload, payload_hash, fetched_at)
select 'shikimori', t.media_type, t.shikimori_id::text, t.id,
       jsonb_strip_nulls(jsonb_build_object(
           'provider', 'shikimori',
           'external_id', t.shikimori_id::text,
           'names', coalesce(n.j, '[]'::jsonb),
           'kind', t.kind,
           'release_status', t.release_status,
           'episodes_total', t.episodes_total,
           'episodes_aired', t.episodes_aired,
           'duration_min', t.duration_min,
           'aired_on', t.aired_on,
           'next_episode_at', t.next_episode_at,
           'score', t.score,
           'description', t.description,
           'poster_url', t.poster_url,
           'age_rating', t.age_rating,
           'adult', t.is_adult,
           'genres', coalesce(g.j, '[]'::jsonb),
           'popularity', t.members,
           'cross_ids', case when t.mal_id is null then '[]'::jsonb
                             else jsonb_build_array(jsonb_build_object('provider', 'mal', 'id', t.mal_id::text)) end
       )),
       'legacy', coalesce(t.synced_at, t.updated_at)
from catalog.titles t
left join names n on n.title_id = t.id
left join genres g on g.title_id = t.id
where t.shikimori_id is not null and t.synced_at is not null
on conflict do nothing;

-- ---------- расписание выхода ----------

create table if not exists catalog.schedule_events (
    id         bigint generated always as identity primary key,
    title_id   bigint        not null references catalog.titles (id) on delete cascade,
    provider   text          not null references catalog.providers (code),
    -- air_jp — эфир в Японии; dub_ru — выход русской озвучки; sub_ru — русские субтитры (задел).
    kind       text          not null constraint schedule_events_kind_check check (kind in ('air_jp', 'dub_ru', 'sub_ru')),
    episode    numeric(7, 2) not null constraint schedule_events_episode_check check (episode >= 0),
    at         timestamptz   not null,
    -- exact — точное время; day — известен только день.
    precision  text          not null default 'exact' constraint schedule_events_precision_check check (precision in ('exact', 'day')),
    fetched_at timestamptz   not null default now(),
    constraint schedule_events_key unique (title_id, provider, kind, episode)
);
create index if not exists schedule_events_kind_at_idx on catalog.schedule_events (kind, at);
create index if not exists schedule_events_title_kind_at_idx on catalog.schedule_events (title_id, kind, at);
create index if not exists schedule_events_provider_idx on catalog.schedule_events (provider);

-- ---------- карантин и ручное управление соответствиями ----------

create table if not exists catalog.quarantine (
    id          bigint generated always as identity primary key,
    provider    text        not null references catalog.providers (code),
    media_type  text        not null default 'anime'
                constraint quarantine_media_type_check check (media_type in ('anime', 'manga', 'ranobe')),
    external_id text        not null,
    kind        text        not null
                constraint quarantine_kind_check check (kind in ('unknown_entity', 'ambiguous_match', 'id_conflict', 'parse_error')),
    detail      text,
    candidates  jsonb       not null default '[]'::jsonb,
    payload     jsonb,
    status      text        not null default 'open'
                constraint quarantine_status_check check (status in ('open', 'resolved', 'ignored')),
    created_at  timestamptz not null default now(),
    resolved_at timestamptz,
    resolution  jsonb
);
create unique index if not exists quarantine_open_key on catalog.quarantine (provider, media_type, external_id, kind) where status = 'open';
create index if not exists quarantine_status_idx on catalog.quarantine (status, created_at);
create index if not exists quarantine_provider_idx on catalog.quarantine (provider);

create table if not exists catalog.match_overrides (
    id          bigint generated always as identity primary key,
    -- pin — внешний тайтл закреплён за каноническим; block — автоматическая привязка к этому тайтлу запрещена.
    kind        text        not null constraint match_overrides_kind_check check (kind in ('pin', 'block')),
    provider    text        not null references catalog.providers (code),
    media_type  text        not null default 'anime'
                constraint match_overrides_media_type_check check (media_type in ('anime', 'manga', 'ranobe')),
    external_id text        not null,
    title_id    bigint      not null references catalog.titles (id) on delete cascade,
    note        text,
    created_by  text,
    created_at  timestamptz not null default now(),
    constraint match_overrides_key unique (kind, provider, media_type, external_id, title_id)
);
-- Закрепление однозначно: внешний тайтл закреплён не больше чем за одним каноническим.
create unique index if not exists match_overrides_pin_key on catalog.match_overrides (provider, media_type, external_id) where kind = 'pin';
create index if not exists match_overrides_title_idx on catalog.match_overrides (title_id);
create index if not exists match_overrides_provider_idx on catalog.match_overrides (provider);

-- Блоки ниже меняют небольшие таблицы и идут после долгих переносов, чтобы блокировки держались недолго.

-- ---------- жанры не привязаны к источнику ----------

alter table catalog.genres alter column shikimori_id drop not null;
-- Канонический код — латинский слаг английского названия; дубли (у Shikimori «Hentai» есть для аниме и манги) получают код только у меньшего id.
alter table catalog.genres add column if not exists code text;
update catalog.genres g set code = s.slug
from (
    select min(id) as id, slug
    from (select id, trim(both '_' from lower(regexp_replace(coalesce(nullif(name_en, ''), 'shikimori_' || shikimori_id::text), '[^a-zA-Z0-9]+', '_', 'g'))) as slug
          from catalog.genres where code is null) x
    where slug <> ''
    group by slug
) s
where g.id = s.id and g.code is null and not exists (select 1 from catalog.genres c where c.code = s.slug);
create unique index if not exists genres_code_key on catalog.genres (code) where code is not null;

create table if not exists catalog.genre_aliases (
    provider text   not null references catalog.providers (code),
    key      text   not null,
    genre_id bigint not null references catalog.genres (id) on delete cascade,
    primary key (provider, key)
);
create index if not exists genre_aliases_genre_idx on catalog.genre_aliases (genre_id);
insert into catalog.genre_aliases (provider, key, genre_id)
select 'shikimori', g.shikimori_id::text,
       coalesce((select c.id from catalog.genres c
                 where c.code = trim(both '_' from lower(regexp_replace(coalesce(nullif(g.name_en, ''), 'shikimori_' || g.shikimori_id::text), '[^a-zA-Z0-9]+', '_', 'g')))), g.id)
from catalog.genres g where g.shikimori_id is not null
on conflict do nothing;

-- ---------- импорт списков не привязан к Shikimori ----------

alter table diary.import_items add column if not exists external_id text;
update diary.import_items set external_id = shikimori_id::text where external_id is null and shikimori_id is not null;
alter table diary.import_items alter column external_id set not null;
do $$
begin
    if exists (select 1 from pg_constraint
               where conname = 'import_items_pkey' and conrelid = 'diary.import_items'::regclass
                 and pg_get_constraintdef(oid) like '%shikimori_id%') then
        alter table diary.import_items drop constraint import_items_pkey;
        alter table diary.import_items add constraint import_items_pkey primary key (job_id, external_id);
    end if;
end;
$$;
alter table diary.import_items alter column shikimori_id drop not null;

-- Допустимые источники импорта — реестр провайдеров, а не фиксированный список в CHECK.
alter table diary.import_jobs drop constraint if exists import_jobs_source_check;
do $$
begin
    if not exists (select 1 from pg_constraint where conname = 'import_jobs_source_fk' and conrelid = 'diary.import_jobs'::regclass) then
        alter table diary.import_jobs add constraint import_jobs_source_fk foreign key (source) references catalog.providers (code) not valid;
    end if;
end;
$$;
alter table diary.import_jobs validate constraint import_jobs_source_fk;
create index if not exists import_jobs_source_idx on diary.import_jobs (source);

-- ---------- изменения существующих больших таблиц: в самом конце ----------
-- ALTER берёт блокировку до конца транзакции, поэтому все долгие переносы выше, а здесь только мгновенные операции над метаданными.
alter table catalog.titles add column if not exists field_sources jsonb not null default '{}'::jsonb;
alter table catalog.titles add column if not exists merged_at timestamptz;
-- Тайтл может существовать без Shikimori (например, только из AniList). Уникальность (media_type, shikimori_id) сохраняется для заполненных значений.
alter table catalog.titles alter column shikimori_id drop not null;
alter table catalog.title_names add column if not exists provider text;
