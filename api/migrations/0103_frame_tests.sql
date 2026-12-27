-- Проверка моделей на кадрах: владелец отмечает удачные и неудачные кадры, потом модели выбирают лучшие вслепую от него (services/arena/frames).
create table if not exists arena.frame_tests (
    id bigint generated always as identity primary key,
    created_at timestamptz not null default now(),
    created_by bigint references hub.users (id) on delete set null,
    -- [{"title_id": 1, "name": "…", "frames": [{"id": "10", "url": "…", "preview": "…"}]}]: снимок, источник может кадры поменять
    titles jsonb not null,
    -- {"<id кадра>": "good" | "bad" | "never"}
    marks jsonb not null default '{}',
    -- когда впервые спросили модели: после этого отметки не меняются
    asked_at timestamptz,
    -- последний признак жизни идущего опроса; null — опрос не идёт
    running_since timestamptz
);

create table if not exists arena.frame_answers (
    test_id bigint not null references arena.frame_tests (id) on delete cascade,
    model text not null,
    title_id bigint not null,
    -- кадры показываем дважды в разном порядке: видно, выбирает модель осознанно или берёт первые
    pass smallint not null constraint frame_answers_pass_check check (pass in (1, 2)),
    best text[] not null default '{}',
    unfit text[] not null default '{}',
    error text,
    latency_ms bigint,
    created_at timestamptz not null default now(),
    primary key (test_id, model, title_id, pass)
);
