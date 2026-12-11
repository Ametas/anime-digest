-- Арена моделей (админка, R6): слепое сравнение ответов двух моделей на один и тот же запрос с диалогом из нескольких ходов.
-- Здесь только данные; выбор пары, лимиты и расчёт расходов — в сервисном слое API (`services/arena`). Это внутренний инструмент выбора модели
-- для рекомендаций, пользователям недоступен. Всё каскадом удаляется вместе с владельцем. Идемпотентно.
create schema if not exists arena;

-- Один диалог: две модели (какая из них «A», решает случайность при создании), общий для обеих системный контекст (роль и профиль владельца,
-- он хранится как есть: тот же префикс кэшируется у поставщика, а оценка потом относится к тому, что модели действительно видели).
-- Оценка одна на диалог и раскрывает названия моделей; после неё диалог закрыт.
create table if not exists arena.battles (
    id          bigint generated always as identity primary key,
    owner_id    bigint      not null references hub.users (id) on delete cascade,
    model_a     text        not null,
    model_b     text        not null,
    system_text text        not null,
    vote        text constraint battles_vote_check check (vote in ('a', 'b', 'tie', 'bad')),
    voted_at    timestamptz,
    created_at  timestamptz not null default now(),
    constraint battles_models_check check (model_a <> model_b),
    constraint battles_vote_time_check check ((vote is null) = (voted_at is null))
);
create index if not exists battles_owner_created_idx on arena.battles (owner_id, created_at desc);

-- Ход диалога: запрос владельца и ответы сторон. У каждой стороны либо ответ, либо ошибка поставщика (сбой одной модели ход не отменяет).
-- Токены: {input, output, cache_read, cache_write}; стоимость в долларах считается на момент хода (цены меняются), `null` — цена неизвестна.
create table if not exists arena.turns (
    battle_id    bigint      not null references arena.battles (id) on delete cascade,
    idx          integer     not null constraint turns_idx_check check (idx >= 1),
    prompt       text        not null constraint turns_prompt_check check (char_length(prompt) between 1 and 4000),
    reply_a      text,
    reply_b      text,
    error_a      text,
    error_b      text,
    usage_a      jsonb,
    usage_b      jsonb,
    latency_a_ms integer,
    latency_b_ms integer,
    cost_a       numeric(12, 6),
    cost_b       numeric(12, 6),
    created_at   timestamptz not null default now(),
    primary key (battle_id, idx),
    constraint turns_a_check check ((reply_a is null) <> (error_a is null)),
    constraint turns_b_check check ((reply_b is null) <> (error_b is null))
);
