-- Один выпуск объединяет несколько тайтлов. Права на отправку принадлежат конкретной версии.
create table if not exists hub.editorial_rubrics (
    code text primary key,
    mode text not null default 'manual' check (mode in ('manual','moderated')),
    model text,
    author text,
    prompt text not null default '' check (char_length(prompt)<=1200),
    checked_at timestamptz
);
insert into hub.editorial_rubrics(code) values ('binge') on conflict do nothing;

create table if not exists hub.editorial_posts (
    id bigint generated always as identity primary key,
    rubric text not null references hub.editorial_rubrics(code),
    day date not null,
    channel bigint check(channel < 0),
    facts jsonb not null,
    unique (id,rubric)
);
create unique index if not exists editorial_daily on hub.editorial_posts(rubric,day) where channel is not null;
-- Резервируем тайтлы только для реальных выпусков, в том числе при ручном запуске.
create table if not exists hub.editorial_items (
    rubric text not null,
    title_id bigint not null,
    post_id bigint not null,
    primary key(rubric,title_id),
    foreign key(post_id,rubric) references hub.editorial_posts(id,rubric)
);
create table if not exists hub.editorial_versions (
    id bigint not null references hub.editorial_posts(id),
    revision integer not null check (revision>0),
    state text not null default 'queued' check (state in
        ('queued','preparing','failed','ready','testing','tested','reviewing','waiting',
         'approved','publish_ready','publishing','published','uncertain','rejected','superseded','expired')),
    author text not null,
    model text,
    prompt text not null,
    note text not null default '',
    caption text not null default '',
    markdown text not null default '',
    cover bytea,
    generated boolean not null default false,
    preview_id integer,
    message_id integer,
    created_at timestamptz not null default now(),
    started_at timestamptz,
    primary key(id,revision)
);
create unique index if not exists editorial_current on hub.editorial_versions(id) where state <> 'superseded';
create index if not exists editorial_pending on hub.editorial_versions(state,started_at)
    where state not in ('superseded','published','tested','failed','uncertain','rejected','expired');
create index if not exists editorial_post_items on hub.editorial_items(post_id,rubric);
