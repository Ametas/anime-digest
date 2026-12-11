-- Усилие Claude в арене: выбирается в настройках админки (а не в `.env`) для каждой модели отдельно. Диалог запоминает усилие обеих сторон на момент
-- создания: оценка относится именно к ним, а сводка группируется по усилию. `null` — умолчание модели. Идемпотентно.
create table if not exists arena.model_settings (
    model      text        primary key,
    effort     text constraint model_settings_effort_check check (effort in ('low', 'medium', 'high', 'xhigh', 'max')),
    updated_at timestamptz not null default now(),
    updated_by bigint      references hub.users (id) on delete set null
);

alter table arena.battles
    add column if not exists effort_a text constraint battles_effort_a_check check (effort_a in ('low', 'medium', 'high', 'xhigh', 'max')),
    add column if not exists effort_b text constraint battles_effort_b_check check (effort_b in ('low', 'medium', 'high', 'xhigh', 'max'));
