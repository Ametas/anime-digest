import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, DataTable, Panel, Skeleton } from '@anime-hub/ui';
import { useProviders } from './hooks';

const breakerTone = (state: string) => (state === 'closed' ? 'ok' : state === 'half_open' ? 'warn' : 'bad');

/** Источники каталога: включён, политика (заморожен владельцем), предохранитель и последняя ошибка. */
export function ProvidersPanel() {
  const { t } = useTranslation('admin');
  const { dateTime, number } = useFormat();
  const q = useProviders();
  return (
    <Panel title={t('catalog.providers.title')}>
      {q.isPending && <Skeleton width="100%" height="5rem" />}
      {q.isError && <p role="alert">{t('catalog.error')}</p>}
      {q.data && (
        <DataTable
          aria-label={t('catalog.providers.title')}
          minWidth={640}
          columns={[
            { key: 'name', label: t('catalog.providers.name') },
            { key: 'state', label: t('catalog.providers.state') },
            { key: 'breaker', label: t('catalog.providers.breaker') },
            { key: 'calls', label: t('catalog.providers.calls'), numeric: true },
            { key: 'error', label: t('catalog.providers.lastError') },
          ]}
          rows={q.data.providers.map((p) => ({
            key: p.provider,
            dim: !p.enabled,
            cells: [
              p.provider,
              <Badge key="s" tone={p.blocked_by_policy ? 'off' : p.enabled ? 'ok' : 'warn'}>{p.blocked_by_policy ? t('catalog.providers.frozen') : p.enabled ? t('catalog.providers.on') : t('catalog.providers.off')}</Badge>,
              p.health ? <Badge key="b" tone={breakerTone(p.health.breaker)}>{p.health.breaker}</Badge> : '—',
              p.health ? `${number(p.health.ok_count)} / ${number(p.health.error_count)}` : '—',
              p.health?.last_error ? `${p.health.last_error}${p.health.last_error_at ? ` · ${dateTime(p.health.last_error_at)}` : ''}` : '—',
            ],
          }))}
        />
      )}
    </Panel>
  );
}
