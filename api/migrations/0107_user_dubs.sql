-- Русская озвучка: предлагать ли её человеку (`docs/i18n-design.md`). Пусто — «как язык»: у русского языка да, у остальных нет.
alter table hub.users
    add column if not exists dubs text
        constraint users_dubs_check check (dubs in ('ru', 'none'));

-- Сайт до сих пор был только русским, поэтому у тех, кто выбрал в боте другой язык, озвучка остаётся как была.
update hub.users set dubs = 'ru' where language <> 'ru' and dubs is null;
