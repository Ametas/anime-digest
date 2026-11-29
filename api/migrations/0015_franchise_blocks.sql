-- Ручное разъединение франшиз (админка): тайтл из этого списка автоматически ни к какой франшизе не привязывается (ни по слагу источника,
-- ни по составу другого источника) и не связывает франшизы между собой. Нужен, когда общий тайтл ошибочно склеил две разные франшизы.
-- Правила привязки и слияния живут в API (`services/catalog/franchise_link.rs`). Идемпотентно.
create table if not exists catalog.franchise_blocks (
    title_id   bigint      primary key references catalog.titles (id) on delete cascade,
    created_at timestamptz not null default now()
);
