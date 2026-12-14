-- Достижения: постоянная выдача, правила секретных наград как данные и видимость достижений в профиле.

-- Выданное не пропадает после правок дневника и каталога. Дата — когда расчёт впервые увидел условие выполненным.
-- Решения администратора (`achievement_overrides`) сильнее. `period_year = 0` — за всё время.
create table if not exists diary.achievement_unlocks (
    user_id     bigint      not null references hub.users (id) on delete cascade,
    period_year integer     not null constraint achievement_unlocks_year_check check (period_year = 0 or period_year >= 1900),
    code        text        not null,
    unlocked_at timestamptz not null default now(),
    primary key (user_id, period_year, code)
);

-- Правила наград за поведение и конкретные тайтлы. Секретные: название и условие видны только тому, кто награду получил.
-- Виды (`kind`) и их параметры (`params`) разбирает `services/diary/achievements/custom.rs`; значок — редкость и иконка из набора `art.rs`.
create table if not exists diary.achievement_rules (
    code      text        primary key constraint achievement_rules_code_check check (code ~ '^[a-z][a-z0-9_]{1,40}$'),
    position  integer     not null unique constraint achievement_rules_position_check check (position > 0),
    kind      text        not null constraint achievement_rules_kind_check check (kind in ('titles', 'genre_completed', 'dropped_early', 'returned', 'planned_pile')),
    params    jsonb       not null default '{}'::jsonb,
    goal      integer     not null constraint achievement_rules_goal_check check (goal between 1 and 100000),
    rarity    text        not null constraint achievement_rules_rarity_check check (rarity in ('common', 'uncommon', 'rare', 'epic', 'legendary', 'mythic')),
    icon      text        not null constraint achievement_rules_icon_check check (icon in ('bolt', 'calendar', 'credits', 'degree', 'heart', 'manga', 'paw', 'planet', 'play', 'star')),
    title     text        not null constraint achievement_rules_title_check check (char_length(title) between 1 and 60),
    condition text        not null constraint achievement_rules_condition_check check (char_length(condition) between 1 and 200),
    enabled   boolean     not null default true,
    updated_at timestamptz not null default now()
);

insert into diary.achievement_rules (code, position, kind, params, goal, rarity, icon, title, condition) values
    ('for_the_plot', 1, 'genre_completed', '{"shikimori_id": 9, "names": ["ecchi", "этти"]}', 10, 'rare', 'manga',
     'Ради сюжета', 'Завершить 10 тайтлов жанра этти'),
    ('loyal_dog', 2, 'titles', '{"ids": ["50392", "58505"]}', 2, 'epic', 'paw',
     'Верный пёс', 'Полностью посмотреть первые два сезона «Раба спецотряда демонического города»'),
    ('professor', 3, 'genre_completed', '{"shikimori_id": 9, "names": ["ecchi", "этти"]}', 50, 'legendary', 'degree',
     'Академик сюжетоведения', 'Завершить 50 тайтлов жанра этти'),
    ('trial_run', 4, 'dropped_early', '{"max_progress": 3}', 10, 'uncommon', 'play',
     'Пробный заход', 'Бросить десять тайтлов, не досмотрев и до четвёртой серии'),
    ('prodigal', 5, 'returned', '{}', 1, 'rare', 'heart',
     'Блудный зритель', 'Досмотреть до конца тайтл, который раньше бросал'),
    ('eternal_plan', 6, 'planned_pile', '{}', 50, 'uncommon', 'calendar',
     'Вечный план', 'Накопить 50 тайтлов в планах')
on conflict (code) do nothing;

-- Что показывать другим в профиле: достижения тоже блок, который можно выключить.
alter table friends.profile_settings add column if not exists show_achievements boolean not null default true;
