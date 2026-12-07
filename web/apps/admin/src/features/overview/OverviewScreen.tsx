import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Columns, Panel, SkeletonTiles, Stat } from '@anime-hub/ui';
import { useQuery } from '@tanstack/react-query';
import { adminApi } from '../../api';
import { ScreenGrid } from '../../shared/ScreenGrid';
import { Tiles } from '../../shared/Tiles';

/** Раздел «Обзор»: пользователи, деньги (Stars), каталог и очередь, регистрации и оплаты за 14 дней. Плотная раскладка: панели в несколько колонок, плитки и графики компактные. */
export function OverviewScreen() {
  const { t } = useTranslation('admin');
  const { number, dayMonth } = useFormat();
  const q = useQuery({
    queryKey: ['admin', 'overview'],
    queryFn: async () => (await adminApi.GET('/v1/admin/overview')).data!,
    staleTime: 30_000,
    refetchInterval: 60_000,
  });
  if (q.isPending) {
    return (
      <ScreenGrid>
        <Panel title={t('overview.users.title')}><SkeletonTiles count={5} compact aria-label={t('common.loading')} /></Panel>
        <Panel title={t('overview.money.title')}><SkeletonTiles count={7} compact /></Panel>
        <Panel title={t('overview.system.title')}><SkeletonTiles count={3} compact /></Panel>
      </ScreenGrid>
    );
  }
  if (q.isError) return <p role="alert">{t('overview.error')}</p>;
  const { users, money } = q.data;
  const n = number;
  return (
    <ScreenGrid>
      <Panel title={t('overview.users.title')}>
        <Tiles dense>
          <Stat compact label={t('overview.users.total')} value={n(users.total)} />
          <Stat compact label={t('overview.users.new')} value={n(users.new_7d)} hint={t('overview.perWeek')} />
          <Stat compact label={t('overview.users.active')} value={n(users.active_7d)} hint={t('overview.perWeek')} />
          <Stat compact label={t('overview.users.pro')} value={n(users.pro)} />
          <Stat compact label={t('overview.users.blocked')} value={n(users.blocked)} />
        </Tiles>
      </Panel>
      <Panel title={t('overview.money.title')} aside={t('overview.money.note')}>
        <Tiles dense>
          <Stat compact label={t('overview.money.day')} value={n(money.stars_1d)} hint={t('payments.stars')} />
          <Stat compact label={t('overview.money.week')} value={n(money.stars_7d)} hint={t('payments.stars')} />
          <Stat compact label={t('overview.money.month')} value={n(money.stars_30d)} hint={t('payments.stars')} />
          <Stat compact label={t('overview.money.total')} value={n(money.stars_total)} hint={t('payments.stars')} />
          <Stat compact label={t('overview.money.payments')} value={n(money.payments_30d)} hint={t('overview.perMonth')} />
          <Stat compact label={t('overview.money.refunded')} value={n(money.refunded_30d)} hint={t('overview.perMonth')} />
          <Stat compact label={t('overview.money.anomalies')} value={n(money.anomalies)} />
        </Tiles>
      </Panel>
      <Panel title={t('overview.system.title')}>
        <Tiles dense>
          <Stat compact label={t('overview.system.titles')} value={n(q.data.titles)} />
          <Stat compact label={t('overview.system.quarantine')} value={n(q.data.open_quarantine)} />
          <Stat compact label={t('overview.system.outbox')} value={n(q.data.outbox_pending)} />
        </Tiles>
      </Panel>
      <Panel title={t('overview.signups')}>
        <Columns aria-label={t('overview.signups')} highlightLast items={q.data.signups_14d.map((d) => ({ key: d.day, label: dayMonth(d.day), value: d.count }))} />
      </Panel>
      <Panel title={t('overview.payments14')} aside={t('payments.stars')}>
        <Columns aria-label={t('overview.payments14')} highlightLast items={q.data.payments_14d.map((d) => ({ key: d.day, label: dayMonth(d.day), value: d.stars }))} />
      </Panel>
    </ScreenGrid>
  );
}
