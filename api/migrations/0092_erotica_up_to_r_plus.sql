-- Эротика — не хентай (решение владельца 25.12.2026): аниме с жанром Erotica открыто до рейтинга R+ включительно. Скрытые из-за него тайтлы
-- отправляем на перепроверку, до ответа источника они остаются скрытыми. Манга, `rx`, хентай, яой и юри не меняются.
update catalog.genres set is_adult = false where code = 'erotica';

update catalog.titles t set synced_at = null
from catalog.source_records r
where r.title_id = t.id and r.provider = 'shikimori' and r.media_type = 'anime' and t.media_type = 'anime' and t.is_adult
  and r.payload ->> 'age_rating' in ('g', 'pg', 'pg_13', 'r', 'r_plus')
  and exists (select 1 from jsonb_array_elements(coalesce(r.payload -> 'genres', '[]'::jsonb)) g where lower(g ->> 'name_en') = 'erotica')
  and not exists (
      select 1 from jsonb_array_elements(coalesce(r.payload -> 'genres', '[]'::jsonb)) g
      where lower(g ->> 'name_en') in ('hentai', 'yaoi', 'yuri', 'doujinshi'));
