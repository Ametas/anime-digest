-- «Мысли вслух» (четверг): маскот рассуждает на тему, которую предложила модель и одобрил владелец, затем опрос.
-- «Итоги и реакции» (воскресенье): коллега отвечает на пост и результат голосования.
insert into hub.editorial_rubrics(code,weekdays) values ('thoughts','{4}'),('recap','{7}') on conflict do nothing;

-- Режим auto: выпуск выходит по расписанию сам, если модератор не вмешался.
alter table hub.editorial_rubrics drop constraint if exists editorial_rubrics_mode_check;
alter table hub.editorial_rubrics add constraint editorial_rubrics_mode_check check (mode in ('manual','moderated','auto'));
alter table hub.editorial_rubrics
    -- раньше этого срока новые темы у модели не просим
    add column if not exists topics_after timestamptz,
    -- topics_wanted: владелец попросил ещё темы, не дожидаясь, пока кончатся старые
    -- день последнего напоминания о пустой очереди тем
    add column if not exists reminded_on date,
    add column if not exists topics_wanted boolean not null default false;

alter table hub.editorial_posts
    add column if not exists auto boolean not null default false,
    -- сообщение с опросом в канале и число голосов по вариантам после его закрытия
    add column if not exists poll_id integer,
    add column if not exists votes integer[];

create table if not exists hub.editorial_topics (
    id bigint generated always as identity primary key,
    question text not null check (char_length(question) between 5 and 200),
    angle text not null check (char_length(angle)<=400),
    options text[] not null check (cardinality(options) between 2 and 6),
    state text not null default 'proposed' check (state in ('proposed','approved','rejected')),
    -- боевой выпуск, который взял тему
    post_id bigint references hub.editorial_posts(id),
    created_at timestamptz not null default now(),
    decided_at timestamptz
);
create unique index if not exists editorial_topics_question on hub.editorial_topics(lower(question));
create index if not exists editorial_topics_open on hub.editorial_topics(state,id) where post_id is null and state<>'rejected';
create index if not exists editorial_topics_post on hub.editorial_topics(post_id) where post_id is not null;
