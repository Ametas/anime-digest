-- Подбор манги (`docs/manga/recommendations.md`). Во франшизы манга не входит, но подбору надо знать, что основная серия, спин-офф и ранобэ — одна история
-- и что она же экранизирована: `series_key` — слаг франшизы у Shikimori, общий с аниме (`catalog.franchise_keys.key`). Заполняет приём записи, у аниме пусто.
alter table catalog.titles add column if not exists series_key text;
create index if not exists titles_series_key_idx on catalog.titles (series_key) where series_key is not null;

update catalog.titles t set series_key = r.payload ->> 'franchise'
from catalog.source_records r
where r.title_id = t.id and r.provider = 'shikimori' and r.media_type = 'manga' and t.media_type = 'manga'
  and t.series_key is distinct from r.payload ->> 'franchise';
