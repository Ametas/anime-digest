import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, DataTable, Panel, SkeletonRows, Switch, toast } from '@anime-hub/ui';
import { Cluster } from '../../shared/Cluster';
import { useProviders, useSwitchProvider } from './hooks';

const breakerTone = (state: string) => (state === 'closed' ? 'ok' : state === 'half_open' ? 'warn' : 'bad');

/**
 * Источники каталога: переключатель «включён» (сильнее `.env`, но не сильнее политики и ключей), предохранитель, счётчики и запросы по дням
 * (сколько от воркера и сколько от пользователей: видно, кто тратит лимит источника). Источник, переключённый вручную, можно вернуть к `.env`.
 */
export function ProvidersPanel() {
  const { t } = useTranslation('admin');
  const { dateTime, number } = useFormat();
  const q = useProviders();
  const change = useSwitchProvider();

  const apply = (code: string, enabled: boolean | null) =>
    change.mutate({ code, enabled }, { onError: () => toast.error(t('catalog.providers.switchFailed')) });

  return (
    <Panel title={t('catalog.providers.title')} aside={t('catalog.providers.hint')} flow>
      {q.isPending && <SkeletonRows rows={4} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('catalog.error')}</p>}
      {q.data && (
        <DataTable
          aria-label={t('catalog.providers.title')}
          minWidth={820}
          columns={[
            { key: 'name', label: t('catalog.providers.name') },
            { key: 'on', label: t('catalog.providers.switch') },
            { key: 'breaker', label: t('catalog.providers.breaker') },
            { key: 'today', label: t('catalog.providers.today'), numeric: true },
            { key: 'week', label: t('catalog.providers.week'), numeric: true },
            { key: 'calls', label: t('catalog.providers.calls'), numeric: true },
            { key: 'error', label: t('catalog.providers.lastError') },
          ]}
          rows={q.data.providers.map((p) => {
            const days = p.health?.calls_by_day ?? [];
            const sum = (pick: 'worker' | 'api', from: number, to: number) => days.slice(from, to).reduce((n, d) => n + d[pick], 0);
            const overridden = p.enabled !== p.default_enabled;
            const reason = p.unavailable ? t(`catalog.providers.unavailable.${p.unavailable}`) : null;
            return {
              key: p.provider,
              dim: !p.enabled,
              cells: [
                p.provider,
                <Cluster key="s">
                  <Switch
                    aria-label={t('catalog.providers.switchLabel', { name: p.provider })}
                    checked={p.enabled}
                    disabled={change.isPending || (!!p.unavailable && !p.enabled)}
                    onCheckedChange={(on) => apply(p.provider, on)}
                  />
                  {reason && <Badge tone="off">{reason}</Badge>}
                  {overridden && (
                    <>
                      <Badge tone="warn">{t('catalog.providers.overridden', { state: p.default_enabled ? t('catalog.providers.on') : t('catalog.providers.off') })}</Badge>
                      <Button size="sm" variant="ghost" disabled={change.isPending} onClick={() => apply(p.provider, null)}>{t('catalog.providers.reset')}</Button>
                    </>
                  )}
                </Cluster>,
                p.health ? <Badge key="b" tone={breakerTone(p.health.breaker)}>{p.health.breaker}</Badge> : '—',
                p.health ? t('catalog.providers.split', { worker: number(sum('worker', 0, 1)), api: number(sum('api', 0, 1)) }) : '—',
                p.health ? t('catalog.providers.split', { worker: number(sum('worker', 0, 7)), api: number(sum('api', 0, 7)) }) : '—',
                p.health ? `${number(p.health.ok_count)} / ${number(p.health.error_count)}` : '—',
                p.health?.last_error ? `${p.health.last_error}${p.health.last_error_at ? ` · ${dateTime(p.health.last_error_at)}` : ''}` : '—',
              ],
            };
          })}
        />
      )}
    </Panel>
  );
}
