-- Поисковикам сообщаем не только о тайтлах, но и о персонажах, франшизах, полках и «похожих»: у них нет title_id, поэтому страница узнаётся по строке —
-- `title:{id}` у тайтла, путь у остальных. Уже отправленное переносим, иначе весь каталог ушёл бы второй раз.
create table if not exists catalog.index_now_sent (
    page text primary key,
    fingerprint text not null,
    sent_at timestamptz not null default now()
);
do $$
begin
    if to_regclass('catalog.index_now_pages') is not null then
        insert into catalog.index_now_sent (page, fingerprint, sent_at)
        select 'title:' || title_id, fingerprint, sent_at from catalog.index_now_pages
        on conflict do nothing;
        drop table catalog.index_now_pages;
    end if;
end $$;
