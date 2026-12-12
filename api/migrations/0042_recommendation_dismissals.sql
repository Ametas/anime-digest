-- «Не интересно» в подборе: тайтлы, которые пользователь скрыл из рекомендаций. Скрытие действует на всю франшизу тайтла (подбор исключает любой тайтл франшизы,
-- в которой есть скрытый) и отменяется удалением строки. Не запись дневника: не влияет на статистику и списки, только на выдачу подбора. Идемпотентно.
create table if not exists diary.recommendation_dismissals (
    user_id    bigint      not null references hub.users (id) on delete cascade,
    title_id   bigint      not null references catalog.titles (id) on delete cascade,
    created_at timestamptz not null default now(),
    primary key (user_id, title_id)
);
create index if not exists recommendation_dismissals_title_id_idx on diary.recommendation_dismissals (title_id);
