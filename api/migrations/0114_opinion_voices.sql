-- Кто из маскотов говорит о тайтле (`docs/mascot-opinions.md`): один на все языки. Выбирает модель по характеру, владелец может поменять.
create table if not exists catalog.opinion_voices (
    title_id   bigint      primary key references catalog.titles (id) on delete cascade,
    mascot     text        not null constraint opinion_voices_mascot_check check (mascot in ('aya', 'rei', 'yuki', 'kai')),
    -- почему именно он, словами модели; пусто — выбран владельцем или запасным правилом
    reason     text,
    manual     boolean     not null default false,
    updated_at timestamptz not null default now()
);
