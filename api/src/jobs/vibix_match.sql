-- Только однозначное совпадение в обе стороны. Русское название само по себе ненадёжно.
-- Второй и последующие сезоны не угадываем по номеру в названии.
with candidates as (
    select t.id, v.video_id,
           count(*) over (partition by t.id) as videos,
           count(*) over (partition by v.video_id) as titles
    from catalog.vibix_videos v
    join catalog.titles t on lower(trim(t.name_orig)) = lower(trim(v.original))
        and extract(year from t.aired_on) = v.release_year
        and ((v.kind = 'movie' and t.kind = 'movie') or (v.kind = 'serial' and t.kind = 'tv'))
    where t.media_type = 'anime' and t.shikimori_id is not null and length(trim(v.original)) > 0
)
insert into catalog.vibix_matches (title_id, video_id, season, origin)
select id, video_id, 1, 'auto' from candidates where videos = 1 and titles = 1
on conflict do nothing
