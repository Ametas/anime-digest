-- Рубрики на проверенных фактах: «Новости» (вторник и пятница днём), «Особенности тайтлов» (вторник), «Под микроскопом» (суббота).
insert into hub.editorial_rubrics(code,weekdays) values ('news','{2,5}'),('details','{2}'),('microscope','{6}') on conflict do nothing;

-- Записи новостного раздела источника. Ссылку и текст храним для пересказа и проверки, в пост они не попадают.
create table if not exists hub.editorial_news (
    provider text not null references catalog.providers(code),
    id bigint not null,
    title text not null,
    body text not null,
    tags text[] not null default '{}',
    anime_id text not null,
    comments integer not null default 0,
    url text not null,
    published_at timestamptz not null,
    -- боевой выпуск, который взял новость
    post_id bigint references hub.editorial_posts(id),
    primary key(provider,id)
);
create index if not exists editorial_news_published on hub.editorial_news(published_at desc);
create index if not exists editorial_news_post on hub.editorial_news(post_id) where post_id is not null;

-- Темы теперь у нескольких рубрик, у части из них — факты с цитатами из источника вместо вариантов опроса.
alter table hub.editorial_topics
    add column if not exists rubric text not null default 'thoughts' references hub.editorial_rubrics(code),
    add column if not exists facts jsonb not null default '[]',
    add column if not exists source text,
    add column if not exists title_id bigint references catalog.titles(id) on delete cascade;
alter table hub.editorial_topics
    drop constraint if exists editorial_topics_options_check,
    drop constraint if exists editorial_topics_state_check;
alter table hub.editorial_topics
    add constraint editorial_topics_options_check check (case when rubric='thoughts' then cardinality(options) between 2 and 6 else cardinality(options)=0 end),
    -- empty — источник прочитан, но фактов не хватило: повторно не берём
    add constraint editorial_topics_state_check check (state in ('proposed','approved','rejected','empty'));
drop index if exists hub.editorial_topics_question;
create unique index if not exists editorial_topics_question on hub.editorial_topics(rubric,lower(question));
drop index if exists hub.editorial_topics_open;
create index if not exists editorial_topics_open on hub.editorial_topics(rubric,state,id) where post_id is null and state in ('proposed','approved');
create index if not exists editorial_topics_title on hub.editorial_topics(title_id) where title_id is not null;
