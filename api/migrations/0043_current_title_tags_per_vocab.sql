-- Текущие теги тайтла по версиям словаря: самый свежий успешный боевой прогон тайтла внутри каждой версии. Раньше выбирался самый свежий прогон вообще, и пилот
-- нового словаря (`v3`) на части тайтлов спрятал бы боевые теги действующего (`v2`). Столбцы те же, читатели не меняются. Идемпотентно.

create or replace view catalog.current_title_tags as
select tt.title_id, tt.tag, tt.level, r.vocab_version
from catalog.title_tags tt
join catalog.tag_runs r on r.id = tt.run_id and r.mode = 'batch'
where tt.run_id = (
    select max(rt.run_id) from catalog.tag_run_titles rt join catalog.tag_runs r2 on r2.id = rt.run_id
    where rt.title_id = tt.title_id and r2.mode = 'batch' and r2.vocab_version = r.vocab_version and rt.error is null
);
