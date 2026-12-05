import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Bars, Panel, Skeleton, Stat } from '@anime-hub/ui';
import { useQuery } from '@tanstack/react-query';
import { adminApi } from '../../api';
import { Tiles } from '../../shared/Tiles';

/** Раздел «Обзор»: пользователи, деньги (Stars), каталог и очередь, регистрации и оплаты за 14 дней. */
export function OverviewScreen() {
  const { t } = useTranslation('admin');
  const { number, dayMonth } = useFormat();
  const q = useQuery({
    queryKey: ['admin', 'overview'],
    queryFn: async () => (await adminApi.GET('/v1/admin/overview')).data!,
    staleTime: 30_000,
    refetchInterval: 60_000,
  });
  if (q.isPending) return <Skeleton width="100%" height="12rem" />;
  if (q.isError) return <p role="alert">{t('overview.error')}</p>;
  const { users, money } = q.data;
  const n = number;
  return (
    <>
      <Panel title={t('overview.users.title')}>
        <Tiles>
          <Stat label={t('overview.users.total')} value={n(users.total)} />
          <Stat label={t('overview.users.new')} value={n(users.new_7d)} hint={t('overview.perWeek')} />
          <Stat label={t('overview.users.active')} value={n(users.active_7d)} hint={t('overview.perWeek')} />
          <Stat label={t('overview.users.pro')} value={n(users.pro)} />
          <Stat label={t('overview.users.blocked')} value={n(users.blocked)} />
        </Tiles>
      </Panel>
      <Panel title={t('overview.money.title')} aside={t('overview.money.note')}>
        <Tiles>
          <Stat label={t('overview.money.day')} value={n(money.stars_1d)} hint={t('payments.stars')} />
          <Stat label={t('overview.money.week')} value={n(money.stars_7d)} hint={t('payments.stars')} />
          <Stat label={t('overview.money.month')} value={n(money.stars_30d)} hint={t('payments.stars')} />
          <Stat label={t('overview.money.total')} value={n(money.stars_total)} hint={t('payments.stars')} />
          <Stat label={t('overview.money.payments')} value={n(money.payments_30d)} hint={t('overview.perMonth')} />
          <Stat label={t('overview.money.refunded')} value={n(money.refunded_30d)} hint={t('overview.perMonth')} />
          <Stat label={t('overview.money.anomalies')} value={n(money.anomalies)} />
        </Tiles>
      </Panel>
      <Panel title={t('overview.system.title')}>
        <Tiles>
          <Stat label={t('overview.system.titles')} value={n(q.data.titles)} />
          <Stat label={t('overview.system.quarantine')} value={n(q.data.open_quarantine)} />
          <Stat label={t('overview.system.outbox')} value={n(q.data.outbox_pending)} />
        </Tiles>
      </Panel>
      <Panel title={t('overview.signups')}>
        <Bars aria-label={t('overview.signups')} items={q.data.signups_14d.map((d) => ({ key: d.day, label: dayMonth(d.day), value: d.count }))} />
      </Panel>
      <Panel title={t('overview.payments14')} aside={t('payments.stars')}>
        <Bars aria-label={t('overview.payments14')} items={q.data.payments_14d.map((d) => ({ key: d.day, label: dayMonth(d.day), value: d.stars, valueLabel: n(d.stars) }))} />
      </Panel>
    </>
  );
}
