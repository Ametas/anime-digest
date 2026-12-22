-- Расписание канала в настройках: время выхода раньше было зашито в код. Минуты от полуночи по Москве.
alter table hub.editorial_rubrics add column if not exists publish_minute smallint not null default 1140
    constraint editorial_rubrics_publish_minute_check check (publish_minute between 540 and 1380);
update hub.editorial_rubrics set publish_minute=960 where code='binge' and publish_minute=1140;
update hub.editorial_rubrics set publish_minute=840 where code='news' and publish_minute=1140;
-- рубрику можно убрать из недели совсем
alter table hub.editorial_rubrics drop constraint if exists editorial_rubrics_weekdays_check;
alter table hub.editorial_rubrics add constraint editorial_rubrics_weekdays_check
    check (cardinality(weekdays) <= 7 and weekdays <@ '{1,2,3,4,5,6,7}'::smallint[]);

alter table hub.digest_settings
    add column if not exists publish_minute smallint not null default 540
        constraint digest_settings_publish_minute_check check (publish_minute between 360 and 720),
    -- выходит сам, если превью не отклонили
    add column if not exists auto boolean not null default false,
    -- пауза всего канала, день включительно: новые выпуски не собираются
    add column if not exists paused_until date;
