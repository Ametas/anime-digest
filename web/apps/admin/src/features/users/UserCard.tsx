import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, EmptyState, Panel, Skeleton } from '@anime-hub/ui';
import { BlockPanel } from './BlockPanel';
import { GrantForm } from './GrantForm';
import { PaymentsTable } from './PaymentsTable';
import { SubscriptionsTable } from './SubscriptionsTable';
import { useUser } from './useUser';

/** Карточка пользователя: профиль, подписки (с отзывом), выдача Pro, платежи и блокировка. */
export function UserCard({ telegramId }: { telegramId: number }) {
  const { t } = useTranslation('admin');
  const { date } = useFormat();
  const user = useUser(telegramId);

  if (user.isPending) return <Skeleton width="100%" height="6rem" />;
  if (user.isError) return <p role="alert">{t('users.error')}</p>;
  if (user.data === null) return <EmptyState title={t('users.notFound')}>{t('users.notFoundHint')}</EmptyState>;
  const u = user.data;

  return (
    <>
      <Panel title={u.username ? `@${u.username}` : String(u.telegram_id)} aside={<Badge tone={u.plan.code === 'free' ? 'neutral' : 'pro'}>{u.plan.name}</Badge>}>
        <dl>
          <dt>{t('users.profile.id')}</dt><dd>{u.telegram_id}</dd>
          <dt>{t('users.profile.since')}</dt><dd>{date(u.created_at)}</dd>
          <dt>{t('users.profile.language')}</dt><dd>{u.language}</dd>
          <dt>{t('users.profile.timezone')}</dt><dd>{u.timezone}</dd>
          <dt>{t('users.profile.status')}</dt><dd>{t(`users.status.${u.status}`, { defaultValue: u.status })}</dd>
        </dl>
      </Panel>
      <Panel title={t('users.subs.title')}>
        {u.subscriptions.length > 0 ? <SubscriptionsTable telegramId={u.telegram_id} items={u.subscriptions} /> : <p>{t('users.subs.empty')}</p>}
      </Panel>
      <Panel title={t('users.grant.title')}><GrantForm telegramId={u.telegram_id} /></Panel>
      <Panel title={t('users.payments.title')}>
        {u.payments.length > 0 ? <PaymentsTable items={u.payments} /> : <p>{t('users.payments.empty')}</p>}
      </Panel>
      <BlockPanel telegramId={u.telegram_id} blocked={u.status === 'blocked'} reason={u.blocked_reason} since={u.blocked_at} />
    </>
  );
}
