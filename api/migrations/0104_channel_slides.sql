-- Кто выбирает кадры для слайдов канала: главная модель и вторая, которая её подтверждает. Нет строки — берутся лучшие по последней проверке.
create table if not exists arena.frame_pickers (
    id smallint primary key default 1 constraint frame_pickers_single_check check (id = 1),
    main text not null,
    second text,
    updated_at timestamptz not null default now(),
    updated_by bigint references hub.users (id) on delete set null
);

-- Карусель выпуска: слайды после обложки (JPEG, по одному на тайтл) и справка модератору, кто выбрал кадры.
alter table hub.editorial_versions add column if not exists slides bytea[] not null default '{}';
alter table hub.editorial_versions add column if not exists slides_note text;
-- Какие кадры уже показывали в этом посте: {"<id тайтла>": ["<id кадра>"]}. «Другие кадры» их не повторяют.
alter table hub.editorial_posts add column if not exists shown_frames jsonb not null default '{}';
