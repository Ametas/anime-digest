-- Франшизы как сущность каталога и два новых настроения дневника (группировка и предпочитаемый источник данных).
-- Франшиза объединяет тайтлы (сезоны, фильмы, спешлы), которые источники относят друг к другу. Тайтл состоит не более чем в одной франшизе.
-- Личность франшизы у источника (слаг Shikimori, uuid AniLiberty, id серии Annict) хранится в franchise_keys: когда ключи разных источников
-- накрывают один и тот же тайтл, франшизы сливаются в одну (логика — в API, не в БД). Названия у франшизы нет: оно берётся у первого сезона в каталоге.
-- Идемпотентно: можно применять повторно.

create table if not exists catalog.franchises (
    id         bigint generated always as identity primary key,
    created_at timestamptz not null default now()
);

create table if not exists catalog.franchise_titles (
    title_id     bigint primary key references catalog.titles (id) on delete cascade,
    franchise_id bigint not null references catalog.franchises (id) on delete cascade
);
create index if not exists franchise_titles_franchise_idx on catalog.franchise_titles (franchise_id);

create table if not exists catalog.franchise_keys (
    provider     text   not null references catalog.providers (code),
    key          text   not null constraint franchise_keys_key_check check (length(key) between 1 and 200),
    franchise_id bigint not null references catalog.franchises (id) on delete cascade,
    primary key (provider, key)
);
create index if not exists franchise_keys_franchise_idx on catalog.franchise_keys (franchise_id);

-- Дневник: группировать сезоны по франшизам (по умолчанию да) и источник, чьи названия, постер и описание пользователь предпочитает.
alter table diary.settings add column if not exists group_franchises boolean not null default true;
alter table diary.settings add column if not exists preferred_source text references catalog.providers (code);
create index if not exists settings_preferred_source_idx on diary.settings (preferred_source) where preferred_source is not null;

-- Франшизы уже известных тайтлов: слаг Shikimori лежит в нормализованной записи источника. Только для тайтлов без франшизы и новых ключей.
do $$
declare
    g   record;
    fid bigint;
begin
    for g in
        select payload ->> 'franchise' as k, array_agg(distinct title_id) as ids
        from catalog.source_records
        where provider = 'shikimori' and media_type = 'anime' and title_id is not null
          and coalesce(payload ->> 'franchise', '') <> ''
        group by 1
    loop
        select franchise_id into fid from catalog.franchise_keys where provider = 'shikimori' and key = g.k;
        if fid is null then
            insert into catalog.franchises default values returning id into fid;
            insert into catalog.franchise_keys (provider, key, franchise_id) values ('shikimori', g.k, fid);
        end if;
        insert into catalog.franchise_titles (title_id, franchise_id)
        select unnest(g.ids), fid
        on conflict (title_id) do nothing;
    end loop;
end $$;
