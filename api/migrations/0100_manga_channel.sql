-- Канал манги: свои рубрики в общей очереди редакции. Какой рубрике какой канал, решает API (`EditorialRubric::channel`).
insert into hub.editorial_rubrics(code,weekdays,publish_minute,model)
select r.code,r.weekdays::smallint[],r.publish_minute,(select model from hub.editorial_rubrics where code='weekend')
from (values
    ('manga_chapters','{1,2,3,4,5,6,7}',600),
    ('manga_after','{1}',1140),
    ('manga_hidden','{3}',1140),
    ('manga_weekend','{5}',1140),
    ('manga_note','{}',1140)
) as r(code,weekdays,publish_minute)
on conflict do nothing;
-- «Свой пост» в день не ограничен ни в одном канале
drop index if exists hub.editorial_daily_open;
create unique index if not exists editorial_daily_open on hub.editorial_posts(rubric,day)
    where channel is not null and closed_at is null and rubric not in ('note','manga_note') and not forced;
