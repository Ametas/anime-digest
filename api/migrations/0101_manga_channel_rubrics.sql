-- Канал манги, остальные рубрики: темы с опросом и итогами, разборы по Википедии, новости.
insert into hub.editorial_rubrics(code,weekdays,publish_minute,model,reader)
select r.code,r.weekdays::smallint[],r.publish_minute,twin.model,twin.reader
from (values
    ('manga_details','details','{2}',1140),
    ('manga_thoughts','thoughts','{4}',1140),
    ('manga_microscope','microscope','{6}',1140),
    ('manga_recap','recap','{7}',1140),
    ('manga_news','news','{2,5}',840)
) as r(code,twin,weekdays,publish_minute) join hub.editorial_rubrics twin on twin.code=r.twin
on conflict do nothing;

alter table hub.editorial_topics drop constraint if exists editorial_topics_options_check;
alter table hub.editorial_topics add constraint editorial_topics_options_check check (
    case when rubric in ('thoughts','manga_thoughts') then cardinality(options) between 2 and 6 else cardinality(options)=0 end);

-- О чём новость: номера аниме и манги у источника пересекаются. `anime_id` хранит номер тайтла этого вида.
alter table hub.editorial_news add column if not exists media_type text not null default 'anime'
    constraint editorial_news_media_type_check check (media_type in ('anime','manga'));
