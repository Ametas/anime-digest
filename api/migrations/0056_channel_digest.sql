-- Тесты не имеют адреса публичной доставки. Одна публикация в день по Москве.
create table if not exists hub.digest_settings (
    singleton boolean primary key default true check(singleton),
    enabled boolean not null default false
);
insert into hub.digest_settings default values on conflict do nothing;

create table if not exists hub.channel_digest (
    id bigint generated always as identity primary key,
    day date not null,
    author text not null,
    caption text not null,
    channel bigint,
    state text not null check(state in ('queued','testing','tested','reviewing','waiting','approved',
        'rejected','publishing','pin','pinning','unpin','unpinning','published','editing','failed')),
    message_id integer,
    previous_id integer,
    checked_at timestamptz not null default now(),
    check ((channel is null) = (state in ('queued','testing','tested') or (state='failed' and channel is null)))
);
create unique index if not exists channel_digest_daily on hub.channel_digest(day) where channel is not null;
create index if not exists channel_digest_tests on hub.channel_digest(id) where state='queued';
