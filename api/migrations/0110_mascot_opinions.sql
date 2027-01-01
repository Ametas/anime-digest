-- «Мнение маскота» на странице тайтла (`docs/mascots.md`): запуски генерации из админки и сами тексты. На сайте виден только одобренный текст.
create table if not exists catalog.opinion_runs (
    id          bigint generated always as identity primary key,
    model       text        not null,
    status      text        not null default 'running' constraint opinion_runs_status_check check (status in ('running', 'done', 'stopped', 'failed')),
    -- сколько текстов заказано (тайтл на двух языках — два текста), написано и не получилось
    planned     integer     not null constraint opinion_runs_planned_check check (planned > 0),
    done        integer     not null default 0,
    failed      integer     not null default 0,
    cost        numeric(12, 6) not null default 0,
    error       text,
    started_by  bigint      references hub.users (id) on delete set null,
    created_at  timestamptz not null default now(),
    finished_at timestamptz
);
create index if not exists opinion_runs_started_by_idx on catalog.opinion_runs (started_by) where started_by is not null;
-- два запуска сразу написали бы (и оплатили) одни и те же тайтлы
create unique index if not exists opinion_runs_one_running_idx on catalog.opinion_runs (status) where status = 'running';

create table if not exists catalog.mascot_opinions (
    title_id   bigint      not null references catalog.titles (id) on delete cascade,
    lang       text        not null constraint mascot_opinions_lang_check check (lang ~ '^[a-z]{2}$'),
    mascot     text        not null constraint mascot_opinions_mascot_check check (mascot in ('aya', 'rei', 'yuki', 'kai')),
    text       text        not null constraint mascot_opinions_text_check check (char_length(text) between 1 and 1000),
    -- draft — ждёт владельца, approved — на сайте, rejected — следующий запуск напишет заново
    status     text        not null default 'draft' constraint mascot_opinions_status_check check (status in ('draft', 'approved', 'rejected')),
    -- замечания проверки, которые остались после переписывания
    notes      text[]      not null default '{}',
    run_id     bigint      references catalog.opinion_runs (id) on delete set null,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    primary key (title_id, lang)
);
create index if not exists mascot_opinions_status_idx on catalog.mascot_opinions (status);
create index if not exists mascot_opinions_run_idx on catalog.mascot_opinions (run_id) where run_id is not null;
