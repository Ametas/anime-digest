-- Фильтр списка дневника «только отслеживаемые» (есть подписка на выход серий или озвучки) запоминается вместе с остальным видом списка.
alter table diary.settings add column if not exists list_tracked boolean not null default false;
