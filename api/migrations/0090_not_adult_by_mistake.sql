-- Отметка `isCensored` у Shikimori бывает и не о хентае («Тетрадь смерти»: рейтинг 17+, взрослых жанров нет), а раньше её хватало, чтобы скрыть
-- аниме. Такие тайтлы отправляем на перепроверку: воркер заново спросит источник по номеру и посчитает 18+ по новому правилу.
-- До этого они остаются скрытыми, как и были.
update catalog.titles t set synced_at = null
from catalog.source_records r
where r.title_id = t.id and r.provider = 'shikimori' and r.media_type = 'anime' and t.media_type = 'anime' and t.is_adult
  and r.payload ->> 'adult' = 'true' and r.payload ->> 'age_rating' in ('g', 'pg', 'pg_13', 'r')
  and not exists (
      select 1 from jsonb_array_elements(coalesce(r.payload -> 'genres', '[]'::jsonb)) g
      where lower(g ->> 'name_en') in ('hentai', 'erotica', 'yaoi', 'yuri', 'doujinshi'));
