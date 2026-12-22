-- Память редакции: пост коллеги, на который ответил автор (channel_memory.rs). Публикация выходит ответом на него.
alter table hub.editorial_versions add column if not exists echo jsonb;
alter table hub.channel_digest
    add column if not exists echo jsonb,
    -- повтор отправки, как у рубрик: неудачные попытки подряд и срок следующей
    add column if not exists attempts integer not null default 0,
    add column if not exists retry_at timestamptz;
-- uncertain — неизвестно, вышла ли публикация; expired — выпуск не успели одобрить.
alter table hub.channel_digest drop constraint if exists channel_digest_check;
alter table hub.channel_digest add constraint channel_digest_check check (
    state in ('queued','preparing','ready','failed')
    or (channel is null and state in ('testing','tested'))
    or (channel is not null and state in ('reviewing','waiting','approved','rejected','uncertain','expired',
        'publishing','pin','pinning','unpin','unpinning','published','editing','edit_ready'))
);
