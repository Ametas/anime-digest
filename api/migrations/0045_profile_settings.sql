-- Что человек показывает в своём профиле друзьям (docs/profile-design.md). Сверх уровня доступа (`friends.grants`, `friends.settings.default_level`):
-- блок виден, только если его позволяет и уровень, и этот выключатель. Своя страница профиля показывает всё. Нет строки — всё включено.
create table if not exists friends.profile_settings (
    user_id           bigint      primary key references hub.users (id) on delete cascade,
    show_stats        boolean     not null default true,
    show_watching     boolean     not null default true,
    show_favorites    boolean     not null default true,
    show_genres       boolean     not null default true,
    show_activity     boolean     not null default true,
    show_mutual       boolean     not null default true,
    updated_at        timestamptz not null default now()
);
