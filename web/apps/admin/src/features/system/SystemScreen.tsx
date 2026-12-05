import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, DataTable, Panel, Skeleton, Stat } from '@anime-hub/ui';
import { useQuery } from '@tanstack/react-query';
import { adminApi } from '../../api';
import { Tiles } from '../../shared/Tiles';

/** Раздел «База и система»: версия и аптайм API, размер базы и крупнейшие таблицы, миграции, очередь событий, Redis. Обновляется раз в 15 секунд. */
export function SystemScreen() {
  const { t } = useTranslation('admin');
  const { number, bytes, span, dateTime } = useFormat();
  const q = useQuery({
    queryKey: ['admin', 'system'],
    queryFn: async () => (await adminApi.GET('/v1/admin/system')).data!,
    refetchInterval: 15_000,
  });
  if (q.isPending) return <Skeleton width="100%" height="12rem" />;
  if (q.isError) return <p role="alert">{t('system.error')}</p>;
  const s = q.data;
  return (
    <>
      <Panel title={t('system.service.title')}>
        <Tiles>
          <Stat label={t('system.service.version')} value={s.version} hint={t('system.service.since', { date: dateTime(s.started_at) })} />
          <Stat label={t('system.service.uptime')} value={span(s.uptime_secs)} />
          <Stat label={t('system.service.redis')} value={<Badge tone={s.redis_ok ? 'ok' : 'bad'}>{s.redis_ok ? t('system.service.redisOk') : t('system.service.redisDown')}</Badge>} />
          <Stat label={t('system.service.outbox')} value={number(s.outbox_pending)} hint={s.outbox_oldest_secs != null ? t('system.service.oldest', { age: span(s.outbox_oldest_secs) }) : t('system.service.empty')} />
        </Tiles>
      </Panel>
      <Panel title={t('system.db.title')}>
        <Tiles>
          <Stat label={t('system.db.size')} value={bytes(s.db_size_bytes)} />
          <Stat label={t('system.db.migrations')} value={number(s.migrations_applied)} hint={s.last_migration ?? undefined} />
        </Tiles>
        <DataTable
          aria-label={t('system.db.tables')}
          minWidth={420}
          columns={[
            { key: 'name', label: t('system.db.table') },
            { key: 'rows', label: t('system.db.rows'), numeric: true },
            { key: 'size', label: t('system.db.tableSize'), numeric: true },
          ]}
          rows={s.tables.map((x) => ({ key: x.name, cells: [x.name, number(x.rows), bytes(x.size_bytes)] }))}
        />
      </Panel>
    </>
  );
}
