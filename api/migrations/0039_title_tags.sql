-- Теги каталога (R10): метки, которые модель ставит тайтлу по описанию и жанрам источников (атмосфера, темп, уровни фансервиса и насилия, «гарем»,
-- «исекай» и т. д.). Жанры источников неполны и различаются, поэтому подбор по ним ненадёжен. Теги мягкие: порядок, фильтры, объяснения; скрытие 18+
-- решает только предикат `visible!`. Словарь тегов и его версия живут в коде (`services/tags/vocab.rs`); здесь — результаты прогонов модели.
-- Пока прогоны пилотные (оценка качества владельцем); боевой прогон по каталогу появится после пилота. Всё каскадом от прогона и тайтла. Идемпотентно.

-- Прогон модели: какая модель, с каким усилием, на какой версии словаря и сколько тайтлов обработано (счётчики обновляются по ходу).
create table if not exists catalog.tag_runs (
    id            bigint generated always as identity primary key,
    model         text        not null,
    effort        text constraint tag_runs_effort_check check (effort in ('low', 'medium', 'high', 'xhigh', 'max')),
    vocab_version text        not null,
    status        text        not null default 'running' constraint tag_runs_status_check check (status in ('running', 'done', 'failed')),
    planned       integer     not null constraint tag_runs_planned_check check (planned > 0),
    done          integer     not null default 0,
    failed        integer     not null default 0,
    cost          numeric(12, 6) not null default 0,
    error         text,
    started_by    bigint      references hub.users (id) on delete set null,
    created_at    timestamptz not null default now(),
    finished_at   timestamptz
);
create index if not exists tag_runs_started_by_idx on catalog.tag_runs (started_by) where started_by is not null;

-- Результат по тайтлу: короткая «атмосферная» строка и свободные слова модели (для её же ориентации в чате), признак «данных мало» (`unknown`:
-- тегов нет), расход токенов. `in_diary` — тайтл взят из дневника владельца: пилот проверяет он сам, а знакомые тайтлы он оценивает надёжнее.
create table if not exists catalog.tag_run_titles (
    run_id     bigint      not null references catalog.tag_runs (id) on delete cascade,
    title_id   bigint      not null references catalog.titles (id) on delete cascade,
    in_diary   boolean     not null default false,
    vibe       text,
    extra      text[]      not null default '{}',
    unknown    boolean     not null default false,
    usage      jsonb,
    cost       numeric(12, 6),
    error      text,
    created_at timestamptz not null default now(),
    primary key (run_id, title_id)
);
create index if not exists tag_run_titles_title_idx on catalog.tag_run_titles (title_id);

-- Тег тайтла в прогоне: флаг или уровень 0–3 (у тегов-уровней), уверенность модели и откуда она это взяла (`text` — из описания и жанров, `memory` — по памяти).
create table if not exists catalog.title_tags (
    run_id     bigint      not null,
    title_id   bigint      not null,
    tag        text        not null,
    level      smallint constraint title_tags_level_check check (level between 0 and 3),
    confidence real        not null constraint title_tags_confidence_check check (confidence between 0 and 1),
    source     text        not null constraint title_tags_source_check check (source in ('text', 'memory')),
    primary key (run_id, title_id, tag),
    foreign key (run_id, title_id) references catalog.tag_run_titles (run_id, title_id) on delete cascade
);
create index if not exists title_tags_tag_idx on catalog.title_tags (tag, title_id);

-- Оценка владельца: тег верный или нет; «чего не хватает» — по тайтлу. Нетронутые теги при сохранении считаются верными.
create table if not exists catalog.tag_reviews (
    run_id     bigint      not null,
    title_id   bigint      not null,
    tag        text        not null,
    verdict    text        not null constraint tag_reviews_verdict_check check (verdict in ('ok', 'wrong')),
    reviewer   bigint      references hub.users (id) on delete set null,
    created_at timestamptz not null default now(),
    primary key (run_id, title_id, tag),
    foreign key (run_id, title_id, tag) references catalog.title_tags (run_id, title_id, tag) on delete cascade
);
create index if not exists tag_reviews_reviewer_idx on catalog.tag_reviews (reviewer) where reviewer is not null;

create table if not exists catalog.tag_review_notes (
    run_id     bigint      not null,
    title_id   bigint      not null,
    missing    text        constraint tag_review_notes_missing_check check (char_length(missing) <= 500),
    reviewer   bigint      references hub.users (id) on delete set null,
    created_at timestamptz not null default now(),
    primary key (run_id, title_id),
    foreign key (run_id, title_id) references catalog.tag_run_titles (run_id, title_id) on delete cascade
);
create index if not exists tag_review_notes_reviewer_idx on catalog.tag_review_notes (reviewer) where reviewer is not null;
