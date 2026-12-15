-- Конструктор наград: загруженные иконки, подсказка до получения, реплики маскота и правило «франшиза целиком».

-- Иконка, загруженная админом: исходник 1024×1024 и больше режется на уровни 128, 256, 512, 1024 (меньше исходника не больше).
create table if not exists diary.achievement_icons (
    id         uuid        primary key default gen_random_uuid(),
    width      integer     not null constraint achievement_icons_width_check check (width between 512 and 4096),
    created_by text        not null,
    created_at timestamptz not null default now()
);

create table if not exists diary.achievement_icon_levels (
    icon_id uuid    not null references diary.achievement_icons (id) on delete cascade,
    size    integer not null constraint achievement_icon_levels_size_check check (size in (128, 256, 512, 1024)),
    png     bytea   not null,
    primary key (icon_id, size)
);

alter table diary.achievement_rules drop constraint if exists achievement_rules_icon_check;
alter table diary.achievement_rules drop constraint if exists achievement_rules_kind_check;
alter table diary.achievement_rules drop constraint if exists achievement_rules_icon_id_check;
alter table diary.achievement_rules
    add column if not exists icon_id uuid references diary.achievement_icons (id),
    -- намёк, видимый до получения (необязательный)
    add column if not exists hint    text constraint achievement_rules_hint_check check (hint is null or char_length(hint) between 1 and 120),
    -- реплики маскота при получении: {"witty": "...", "warm": "...", "dramatic": "..."}, каждая необязательна
    add column if not exists replies jsonb not null default '{}'::jsonb constraint achievement_rules_replies_check check (jsonb_typeof(replies) = 'object');
alter table diary.achievement_rules
    add constraint achievement_rules_icon_check check (icon in ('bolt', 'calendar', 'credits', 'degree', 'heart', 'manga', 'paw', 'planet', 'play', 'star', 'custom')),
    add constraint achievement_rules_icon_id_check check ((icon = 'custom') = (icon_id is not null)),
    add constraint achievement_rules_kind_check check (kind in ('titles', 'genre_completed', 'dropped_early', 'returned', 'planned_pile', 'franchise_complete'));
create index if not exists achievement_rules_icon_idx on diary.achievement_rules (icon_id) where icon_id is not null;
