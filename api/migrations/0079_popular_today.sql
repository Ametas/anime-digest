-- «Популярное сегодня» считает зрителей по отметкам серий за сутки: без индекса это перебор всего журнала на каждое открытие главной.
create index if not exists events_progress_created_idx on diary.events (created_at) where kind = 'progress';
