import { AwardPanel } from './AwardPanel';
import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, EmptyState, Panel, SkeletonRows } from '@anime-hub/ui';
import { useNavigate } from 'react-router';
import { Facts } from '../../shared/Facts';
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
  const navigate = useNavigate();

  if (user.isPending) return <SkeletonRows rows={6} aria-label={t('common.loading')} />;
  if (user.isError) return <p role="alert">{t('users.error')}</p>;
  if (user.data === null) return <EmptyState title={t('users.notFound')}>{t('users.notFoundHint')}</EmptyState>;
  const u = user.data;

  return (
    <>
      <Panel title={u.username ? `@${u.username}` : String(u.telegram_id)} aside={<Badge tone={u.plan.code === 'free' ? 'neutral' : 'pro'}>{u.plan.name}</Badge>}>
        <Facts
          items={[
            { label: t('users.profile.id'), value: u.telegram_id },
            { label: t('users.profile.since'), value: date(u.created_at) },
            { label: t('users.profile.language'), value: u.language },
            { label: t('users.profile.timezone'), value: u.timezone },
            { label: t('users.profile.status'), value: t(`users.status.${u.status}`, { defaultValue: u.status }) },
          ]}
        />
        <Button size="sm" onClick={() => void navigate(`/visits?u=${u.telegram_id}&days=90`)}>{t('users.visits')}</Button>
      </Panel>
      <AwardPanel telegramId={u.telegram_id} timezone={u.timezone} created={u.created_at} />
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
