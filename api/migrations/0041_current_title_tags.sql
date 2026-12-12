-- Текущие теги тайтла для подбора (R10): теги самого свежего успешного боевого (пакетного) прогона. Пилотные прогоны владельца в подбор не попадают.
-- Тайтл, ушедший в «данных мало», остаётся без тегов. Версия словаря в представлении нужна, чтобы код читал только теги своего словаря: после смены словаря
-- старые прогоны не подмешиваются. Представление, не таблица: источник правды — результаты прогонов. Идемпотентно.

create or replace view catalog.current_title_tags as
select tt.title_id, tt.tag, tt.level, r.vocab_version
from catalog.title_tags tt
join catalog.tag_runs r on r.id = tt.run_id and r.mode = 'batch'
where tt.run_id = (
    select max(rt.run_id) from catalog.tag_run_titles rt join catalog.tag_runs r2 on r2.id = rt.run_id
    where rt.title_id = tt.title_id and r2.mode = 'batch' and rt.error is null
);
