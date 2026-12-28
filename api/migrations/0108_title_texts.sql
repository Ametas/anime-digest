-- Тексты тайтла на других языках (`docs/i18n-design.md`). Отдельно от `source_records`: источник текста не становится голосом в данных каталога.
-- Строка без описания тоже нужна: она помнит, что тайтл уже проверяли, и когда.
create table if not exists catalog.title_texts (
    title_id    bigint      not null references catalog.titles (id) on delete cascade,
    lang        text        not null check (lang ~ '^[a-z]{2}$' and lang <> 'ru'),
    name        text,
    description text,
    -- чей текст описания («MAL Rewrite», «ANN»): показываем подписью
    credit      text,
    source      text        not null references catalog.providers (code),
    checked_at  timestamptz not null default now(),
    primary key (title_id, lang)
);
create index if not exists title_texts_source_idx on catalog.title_texts (source);
