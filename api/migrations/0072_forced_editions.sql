-- Выпуск вне расписания: администратор публикует его сам, без превью и часов выхода. Таких выпусков в день может быть несколько,
-- в счёт автосбора и недельного лимита они не идут.
alter table hub.editorial_posts add column if not exists forced boolean not null default false;
drop index if exists hub.editorial_daily_open;
create unique index if not exists editorial_daily_open on hub.editorial_posts(rubric,day)
    where channel is not null and closed_at is null and rubric<>'note' and not forced;
-- Утренний дайджест остаётся один на день: вне расписания выходит он же, но не ждёт одобрения и окна с 9 до 10.
alter table hub.channel_digest add column if not exists forced boolean not null default false;
