import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Columns, CountUp, Dot, SkeletonTiles, Stat } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { useProviders } from '../catalog';
import { useOverview } from '../overview';
import { useSystem } from '../system';
import styles from './Today.module.css';

/** Главные числа недели: набегают при открытии, рядом ход за 14 дней. */
export function WeekNumbers() {
  const { t } = useTranslation('admin');
  const { number, dayMonth } = useFormat();
  const q = useOverview();
  if (q.isPending) return <SkeletonTiles count={4} aria-label={t('common.loading')} />;
  if (q.isError) return <p role="alert">{t('overview.error')}</p>;
  const { users, money, signups_14d: signups, payments_14d: payments } = q.data;
  const count = (value: number) => <CountUp value={value} format={number} />;
  const spark = (label: string, days: { day: string; value: number }[]) =>
    <Columns bare highlightLast aria-label={label} items={days.map((d) => ({ key: d.day, label: dayMonth(d.day), value: d.value }))} />;
  return (
    <div className={styles.numbers} data-appear>
      <Stat label={t('today.numbers.new')} value={count(users.new_7d)} hint={spark(t('overview.signups'), signups.map((d) => ({ day: d.day, value: d.count })))} />
      <Stat label={t('today.numbers.active')} value={count(users.active_7d)} hint={t('today.numbers.ofAll', { n: number(users.total) })} />
      <Stat label={t('today.numbers.stars')} value={count(money.stars_7d)} hint={spark(t('overview.payments14'), payments.map((d) => ({ day: d.day, value: d.stars })))} />
      <Stat label={t('overview.users.pro')} value={count(users.pro)} hint={t('today.numbers.month', { n: number(money.payments_30d) })} />
    </div>
  );
}

function Sign({ tone, to, children }: { tone: 'ok' | 'warn' | 'bad'; to: string; children: ReactNode }) {
  return <li><Dot tone={tone} /><Link to={to}>{children}</Link></li>;
}

/** Служебная строка: всё ли работает. Каждый пункт ведёт туда, где это видно подробно. */
export function Service() {
  const { t } = useTranslation('admin');
  const system = useSystem(60_000).data;
  const providers = useProviders().data?.providers.filter((p) => p.enabled) ?? [];
  const money = useOverview().data?.money;
  const down = providers.filter((p) => p.health?.breaker === 'open').length;
  return (
    <ul className={styles.service} aria-label={t('today.service.title')}>
      {system && <Sign tone={system.redis_ok ? 'ok' : 'bad'} to="/system">{t(system.redis_ok ? 'today.service.ok' : 'today.service.redis')}</Sign>}
      {providers.length > 0 && <Sign tone={down > 0 ? 'bad' : 'ok'} to="/catalog">{t('today.service.sources', { n: providers.length - down, total: providers.length })}</Sign>}
      {system && system.outbox_pending > 0 && <Sign tone="warn" to="/system">{t('today.service.outbox', { n: system.outbox_pending })}</Sign>}
      {money && money.anomalies > 0 && <Sign tone="warn" to="/payments?anomaly=1">{t('today.service.anomalies', { n: money.anomalies })}</Sign>}
    </ul>
  );
}
