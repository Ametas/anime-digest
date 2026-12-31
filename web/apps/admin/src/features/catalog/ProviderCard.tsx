import type { components } from '@anime-hub/api/admin';
import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Accordion, Button, Columns, Dot, Panel } from '@anime-hub/ui';
import { Facts } from '../../shared/Facts';
import { OperationPanel } from './OperationPanel';
import { OPERATIONS } from './operations';
import styles from './Sources.module.css';

export type Provider = components['schemas']['ProviderStatus'];
const PURGE = OPERATIONS.find((op) => op.key === 'purge')!;

/** Состояние источника одной строкой: причина, почему выключен, важнее предохранителя. */
export function ProviderState({ provider: p }: { provider: Provider }) {
  const { t } = useTranslation('admin');
  const state = p.unavailable ? `unavailable.${p.unavailable}` : !p.enabled ? 'off' : `breakers.${p.health?.breaker ?? 'closed'}`;
  const tone = p.unavailable || !p.enabled ? 'off' : p.health?.breaker === 'open' ? 'bad' : p.health?.breaker === 'half_open' ? 'warn' : 'ok';
  return <span className={styles.state}><Dot tone={tone} />{t(`catalog.providers.${state}`)}</span>;
}

/** Сколько запросов ушло с `from` по `to` день: от воркера и от пользователей. */
const calls = (p: Provider, to: number) => (p.health?.calls_by_day ?? []).slice(0, to).reduce((n, d) => ({ worker: n.worker + d.worker, api: n.api + d.api }), { worker: 0, api: 0 });
export const callsToday = (p: Provider) => { const { worker, api } = calls(p, 1); return worker + api; };

/** Запросы за 7 дней столбиками, от старых к свежим. */
export function CallBars({ provider: p, bare }: { provider: Provider; bare?: boolean }) {
  const { t } = useTranslation('admin');
  const { dayNumeric } = useFormat();
  const days = [...(p.health?.calls_by_day ?? [])].slice(0, 7).reverse();
  return <Columns bare={bare} highlightLast aria-label={t('catalog.providers.chart', { name: p.provider })} items={days.map((d) => ({ key: d.day, label: dayNumeric(d.day), value: d.worker + d.api }))} />;
}

/** Карточка источника: что с ним, сколько он отвечает, последняя ошибка, возврат к `.env` и очистка. */
export function ProviderCard({ provider: p, onReset, pending }: { provider: Provider; onReset: () => void; pending: boolean }) {
  const { t } = useTranslation('admin');
  const { dateTime, number } = useFormat();
  const split = (to: number) => { const { worker, api } = calls(p, to); return t('catalog.providers.split', { worker: number(worker), api: number(api) }); };
  return (
    <>
      <Panel title={p.provider} aside={<ProviderState provider={p} />} flow>
        {p.enabled !== p.default_enabled && (
          <div className={styles.override}>
            <span>{t('catalog.providers.overridden', { state: p.default_enabled ? t('catalog.providers.on') : t('catalog.providers.off') })}</span>
            <Button size="sm" disabled={pending} onClick={onReset}>{t('catalog.providers.reset')}</Button>
          </div>
        )}
        {p.health ? (
          <>
            <CallBars provider={p} />
            <Facts items={[
              { label: t('catalog.providers.today'), value: split(1) },
              { label: t('catalog.providers.week'), value: split(7) },
              { label: t('catalog.providers.calls'), value: `${number(p.health.ok_count)} / ${number(p.health.error_count)}` },
              { label: t('catalog.providers.lastError'), value: p.health.last_error ? `${p.health.last_error}${p.health.last_error_at ? ` · ${dateTime(p.health.last_error_at)}` : ''}` : '—' },
            ]} />
            <p>{t('catalog.providers.hint')}</p>
          </>
        ) : <p>{t('catalog.providers.never')}</p>}
      </Panel>
      <Panel><Accordion type="single" collapsible><OperationPanel op={PURGE} preset={{ code: p.provider }} /></Accordion></Panel>
    </>
  );
}
