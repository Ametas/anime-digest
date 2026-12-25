-- Приглашение маскота в мангу после последней серии (`docs/manga/anime-link.md`, решение владельца 26.12.2026).
-- Главы, знакомые по аниме: прогресс стоит на них, чтобы читать дальше, но прочитанными они не считаются, пока человек не отметит их сам.
alter table diary.entries
    add column if not exists known_chapters integer not null default 0
        constraint entries_known_chapters_check check (known_chapters >= 0);

-- «Не сейчас»: к этой манге больше не зовём.
create table if not exists diary.manga_invites_declined (
    user_id    bigint      not null references hub.users (id) on delete cascade,
    title_id   bigint      not null references catalog.titles (id) on delete cascade,
    created_at timestamptz not null default now(),
    primary key (user_id, title_id)
);
create index if not exists manga_invites_declined_title on diary.manga_invites_declined (title_id);
