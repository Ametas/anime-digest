-- Только решения администратора. Отсутствие строки возвращает расчёт по дневнику.
create table if not exists diary.achievement_overrides (
    user_id bigint not null references hub.users(id) on delete cascade,
    period_year integer not null check (period_year = 0 or period_year >= 1900),
    code text not null,
    granted boolean not null,
    changed_at timestamptz not null default now(),
    primary key (user_id, period_year, code)
);
