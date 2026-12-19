-- Подготовка одинакова для тестов и канала. Адрес определяет доступный путь доставки.
alter table hub.channel_digest
    drop constraint if exists channel_digest_state_check,
    drop constraint if exists channel_digest_check,
    add column if not exists cover bytea,
    add column if not exists revision bigint not null default 0,
    add column if not exists started_at timestamptz,
    add column if not exists finished_at timestamptz;
alter table hub.channel_digest add constraint channel_digest_check check (
    state in ('queued','preparing','ready','failed')
    or (channel is null and state in ('testing','tested'))
    or (channel is not null and state in ('reviewing','waiting','approved','rejected',
        'publishing','pin','pinning','unpin','unpinning','published','editing','edit_ready'))
);
create index if not exists channel_digest_pending on hub.channel_digest(id)
    where state in ('queued','preparing','ready');
