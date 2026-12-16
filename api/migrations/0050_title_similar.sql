-- «С этим смотрят»: списки похожих тайтлов Shikimori (`GET /api/animes/{id}/similar`), пилот коллаборативного сигнала для подбора.
-- Храним только тайтлы, которые есть в нашем каталоге, но с исходным местом в списке Shikimori (`rank`, с 0); состояние загрузки — отдельно,
-- чтобы пустой список (у тайтла нет похожих) не загружался заново.
create table if not exists catalog.title_similar (
    title_id   bigint   not null references catalog.titles (id) on delete cascade,
    similar_id bigint   not null references catalog.titles (id) on delete cascade,
    rank       smallint not null constraint title_similar_rank_check check (rank >= 0),
    primary key (title_id, similar_id)
);
create index if not exists title_similar_similar_idx on catalog.title_similar (similar_id);

create table if not exists catalog.title_similar_state (
    title_id   bigint      primary key references catalog.titles (id) on delete cascade,
    fetched_at timestamptz not null default now(),
    -- сколько тайтлов в списке Shikimori и сколько из них нашлось в нашем каталоге
    total      integer     not null constraint title_similar_state_total_check check (total >= 0),
    resolved   integer     not null constraint title_similar_state_resolved_check check (resolved >= 0)
);
