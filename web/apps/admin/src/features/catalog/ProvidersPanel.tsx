import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, DataTable, Panel, Reveal, SkeletonRows, Switch, toast } from '@anime-hub/ui';
import { useSearchParams } from 'react-router';
import { Aside, Split, useWide } from '../../shared/Split';
import { useProviders, useSwitchProvider } from './hooks';
import { CallBars, callsToday, ProviderCard, ProviderState } from './ProviderCard';
import styles from './Sources.module.css';

/**
 * Источники каталога: состояние, запросы за неделю и переключатель (сильнее `.env`, но не сильнее политики и ключей). Подробности и очистка —
 * в карточке выбранного (`?p=`): рядом со списком или под ним, где тесно.
 */
export function ProvidersPanel() {
  const { t } = useTranslation('admin');
  const { number } = useFormat();
  const q = useProviders();
  const change = useSwitchProvider();
  const wide = useWide();
  const [params, setParams] = useSearchParams();
  const items = q.data?.providers ?? [];
  const picked = items.find((p) => p.provider === params.get('p')) ?? (wide ? items[0] : undefined);
  const apply = (code: string, enabled: boolean | null) =>
    change.mutate({ code, enabled }, { onError: () => toast.error(t('catalog.providers.switchFailed')) });
  const table = (
    <Panel aria-label={t('catalog.providers.title')} flow>
      {q.isPending && <SkeletonRows rows={4} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('catalog.error')}</p>}
      {items.length > 0 && (
        <DataTable
          aria-label={t('catalog.providers.title')}
          minWidth={560}
          columns={[
            { key: 'name', label: t('catalog.providers.name') },
            { key: 'state', label: t('catalog.providers.state') },
            { key: 'week', label: t('catalog.providers.week') },
            { key: 'today', label: t('catalog.providers.today'), numeric: true },
            { key: 'on', label: t('catalog.providers.switch') },
          ]}
          rows={items.map((p) => ({
            key: p.provider,
            open: true,
            dim: !p.enabled,
            cells: [
              <Button key="n" variant="row" aria-current={picked === p ? 'true' : undefined} onClick={() => setParams({ p: p.provider }, { replace: true })}>{p.provider}</Button>,
              <ProviderState key="s" provider={p} />,
              <div key="w" className={styles.bars}>{p.health && <CallBars provider={p} bare />}</div>,
              p.health ? number(callsToday(p)) : '—',
              <span key="o" className={styles.above}>
                <Switch aria-label={t('catalog.providers.switchLabel', { name: p.provider })} checked={p.enabled}
                  disabled={change.isPending || (!!p.unavailable && !p.enabled)} onCheckedChange={(on) => apply(p.provider, on)} />
              </span>,
            ],
          }))}
        />
      )}
    </Panel>
  );
  const card = picked && <ProviderCard key={picked.provider} provider={picked} pending={change.isPending} onReset={() => apply(picked.provider, null)} />;
  if (wide && picked) return <Split kind="side">{table}<Aside id={picked.provider}>{card}</Aside></Split>;
  return <>{table}<Reveal open={picked !== undefined}><div className={styles.card}>{card}</div></Reveal></>;
}
