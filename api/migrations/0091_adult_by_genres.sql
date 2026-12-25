-- 18+ у Shikimori теперь решают жанры, а не отметка `isCensored` (docs/manga/README.md, `providers::adult`). Всё, что скрыто без взрослого жанра и без
-- рейтинга rx, отправляем на перепроверку: воркер заново спросит источник по номеру. До ответа тайтлы остаются скрытыми, как и были.
with doubtful as (
    update catalog.titles t set synced_at = null
    from catalog.source_records r
    where r.title_id = t.id and r.provider = 'shikimori' and r.media_type = t.media_type and t.is_adult
      and r.payload ->> 'adult' = 'true' and coalesce(r.payload ->> 'age_rating', '') <> 'rx'
      and not exists (
          select 1 from jsonb_array_elements(coalesce(r.payload -> 'genres', '[]'::jsonb)) g
          where lower(g ->> 'name_en') in ('hentai', 'erotica', 'yaoi', 'yuri', 'doujinshi'))
    returning t.id, t.media_type)
update catalog.source_records r set fetched_at = 'epoch'
from doubtful d
where r.title_id = d.id and r.provider = 'shikimori' and d.media_type = 'manga' and r.media_type = 'manga';
