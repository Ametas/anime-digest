-- Состояние манги у MangaUpdates дословно: у манхвы главы бывают посчитаны внутри сезонов, и по этому тексту их переводят в общий счёт.
alter table catalog.anime_coverage add column if not exists status text not null default '';
-- Такие заметки перечитываем при ближайшем проходе, а не через месяц.
update catalog.anime_coverage set checked_at=now()-interval '31 days' where starts ~* '(^|/ )s\d+,' or ends ~* '(^|/ )s\d+,';
