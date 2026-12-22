-- Выпуск, который не вышел (истёк, не собрался, не доставлен в модерацию), закрывается: тайтлы возвращаются в отбор,
-- в тот же день можно собрать новый. Отклонённый вручную выпуск остаётся: его тайтлы больше не предлагаем.
alter table hub.editorial_posts add column if not exists closed_at timestamptz;
drop index if exists hub.editorial_daily;
create unique index if not exists editorial_daily_open on hub.editorial_posts(rubric,day)
    where channel is not null and closed_at is null;

alter table hub.editorial_versions
    -- реплика модели отдельно от текста: память автора и запрос правки
    add column if not exists remark text,
    -- неудачные попытки отправки и срок следующей
    add column if not exists attempts integer not null default 0,
    add column if not exists retry_at timestamptz,
    -- почему версия не вышла (код, подпись даёт интерфейс)
    add column if not exists reason text;
create index if not exists editorial_versions_author on hub.editorial_versions(author,created_at desc)
    where remark is not null;

-- Дни недели автосбора по ISO: 1 — понедельник, 7 — воскресенье.
alter table hub.editorial_rubrics add column if not exists weekdays smallint[] not null default '{1,2,3,4,5,6,7}'
    constraint editorial_rubrics_weekdays_check check (cardinality(weekdays) between 1 and 7 and weekdays <@ '{1,2,3,4,5,6,7}'::smallint[]);
update hub.editorial_rubrics set weekdays='{6}' where code='binge';

-- Возвращаем тайтлы выпусков, которые не вышли до этой миграции. Неизвестный исход публикации (preview_id уже есть) не трогаем.
update hub.editorial_posts p set closed_at=now()
where p.channel is not null and exists(select from hub.editorial_versions v where v.id=p.id
    and (v.state in ('expired','failed') or (v.state='uncertain' and v.preview_id is null)));
delete from hub.editorial_items i using hub.editorial_posts p where p.id=i.post_id and p.closed_at is not null;
