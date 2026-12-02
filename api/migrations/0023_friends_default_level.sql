-- Общий уровень видимости дневника для друзей и «наследование» в настройке по конкретному другу.
-- `friends.settings.default_level` — что человек показывает всем друзьям, пока не задал иначе для конкретного.
-- `friends.grants.level IS NULL` — «как у всех»: действует общий уровень; значение — личная настройка, она выше общей.
-- Уже выданные уровни остаются личными (в том числе `none`): общий уровень их тихо не откроет. Идемпотентно.
alter table friends.settings
    add column if not exists default_level text not null default 'none'
        constraint settings_default_level_check check (default_level in ('none', 'list', 'ratings', 'history'));

alter table friends.grants alter column level drop not null;
alter table friends.grants alter column level drop default;
