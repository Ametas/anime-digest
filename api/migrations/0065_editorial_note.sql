-- «Свой пост»: текст пишет владелец. Таких выпусков в день может быть несколько.
insert into hub.editorial_rubrics(code) values ('note') on conflict do nothing;
drop index if exists hub.editorial_daily_open;
create unique index if not exists editorial_daily_open on hub.editorial_posts(rubric,day)
    where channel is not null and closed_at is null and rubric<>'note';
