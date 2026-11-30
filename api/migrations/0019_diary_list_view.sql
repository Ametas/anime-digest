-- Вид списка дневника, который помнит API: статус (вкладка), сортировка и жанр. Бот и будущий сайт открывают список в том виде, в каком пользователь его оставил.
-- null в list_status — «все статусы», null в list_genre — «все жанры». Идемпотентно.
alter table diary.settings add column if not exists list_status text
    constraint settings_list_status_check check (list_status in ('planned', 'watching', 'completed', 'on_hold', 'dropped'));
alter table diary.settings add column if not exists list_sort text not null default 'recent'
    constraint settings_list_sort_check check (list_sort in ('recent', 'name'));
alter table diary.settings add column if not exists list_genre bigint references catalog.genres (id) on delete set null;
create index if not exists settings_list_genre_idx on diary.settings (list_genre);
