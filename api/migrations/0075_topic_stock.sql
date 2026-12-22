-- Запас тем на рубрику: сколько держать и нужно ли владельцу одобрять каждую. Готовый пост одобряется отдельно в любом случае.
alter table hub.editorial_rubrics
    add column if not exists topics_target smallint not null default 5
        constraint editorial_rubrics_topics_target_check check (topics_target between 1 and 10),
    add column if not exists topics_auto boolean not null default false;
