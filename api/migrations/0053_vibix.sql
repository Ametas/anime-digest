-- Видео не участвует в поиске. Публикуем только целый проход, без дыр при обрыве связи.
create table if not exists catalog.vibix_stage (
    video_id bigint primary key check (video_id > 0),
    kind text not null check (kind in ('movie', 'serial')),
    original text,
    russian text,
    release_year integer,
    kp_id bigint,
    imdb_id text,
    iframe_url text
);
create table if not exists catalog.vibix_videos (like catalog.vibix_stage including all);
create index if not exists vibix_kp_idx on catalog.vibix_videos (kp_id);
create index if not exists vibix_imdb_idx on catalog.vibix_videos (imdb_id);

-- У разных сезонов Shikimori может быть один и тот же сериал КП/IMDb.
create table if not exists catalog.vibix_matches (
    title_id bigint primary key references catalog.titles(id) on delete cascade,
    video_id bigint not null,
    season integer not null check (season > 0),
    origin text not null check (origin in ('auto', 'manual')),
    unique (video_id, season)
);
insert into catalog.sync_state(key) values ('vibix') on conflict do nothing;
