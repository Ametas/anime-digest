import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Dot, EmptyState, Panel, Reveal, SkeletonRows, Tabs, TabsList, TabsPages, TabsTrigger } from '@anime-hub/ui';
import { useState } from 'react';
import { Link } from 'react-router';
import { Cluster } from '../../shared/Cluster';
import { Facts } from '../../shared/Facts';
import { AwardPanel } from './AwardPanel';
import { BlockPanel } from './BlockPanel';
import { GrantForm } from './GrantForm';
import { PaymentsTable } from './PaymentsTable';
import { SubscriptionsTable } from './SubscriptionsTable';
import { useUser } from './useUser';

/** Карточка пользователя: профиль с действиями (их формы раскрываются по нажатию) и вкладки с подписками, платежами и наградами. */
export function UserCard({ telegramId }: { telegramId: number }) {
  const { t } = useTranslation('admin');
  const { date } = useFormat();
  const user = useUser(telegramId);
  const [action, setAction] = useState<'grant' | 'block' | null>(null);
  const [tab, setTab] = useState<'subs' | 'payments' | 'awards'>('subs');

  if (user.isPending) return <SkeletonRows rows={6} aria-label={t('common.loading')} />;
  if (user.isError) return <p role="alert">{t('users.error')}</p>;
  if (user.data === null) return <EmptyState title={t('users.notFound')}>{t('users.notFoundHint')}</EmptyState>;
  const u = user.data;

  const toggle = (next: 'grant' | 'block') => setAction(action === next ? null : next);
  const done = () => setAction(null);
  const blocked = u.status === 'blocked';

  return (
    <>
      <Panel title={u.username ? `@${u.username}` : (u.display_name ?? String(u.key))} aside={<Badge key={u.plan.code} tone={u.plan.code === 'free' ? 'neutral' : 'pro'}>{u.plan.name}</Badge>} flow>
        <Facts
          items={[
            { label: t('users.profile.id'), value: u.telegram_id ?? t('users.profile.noTelegram') },
            { label: t('users.profile.logins'), value: u.logins.map((l) => t(`users.login.${l}`, { defaultValue: l })).join(', ') },
            { label: t('users.profile.since'), value: date(u.created_at) },
            { label: t('users.profile.language'), value: u.language },
            { label: t('users.profile.timezone'), value: u.timezone },
            { label: t('users.profile.status'), value: <><Dot tone={blocked ? 'bad' : 'ok'} />{t(`users.status.${u.status}`, { defaultValue: u.status })}</> },
          ]}
        />
        <Cluster>
          <Button size="sm" variant="fill" aria-expanded={action === 'grant'} onClick={() => toggle('grant')}>{t('users.grant.title')}</Button>
          <Button size="sm" aria-expanded={action === 'block'} onClick={() => toggle('block')}>{t(blocked ? 'users.block.lift' : 'users.block.title')}</Button>
          {u.telegram_id != null && <Button asChild size="sm" variant="ghost"><Link to={`/visits?u=${u.telegram_id}&days=90`}>{t('users.visits')}</Link></Button>}
        </Cluster>
      </Panel>
      <Reveal open={action !== null}>
        {action === 'grant' && <Panel title={t('users.grant.title')}><GrantForm telegramId={u.key} onDone={done} /></Panel>}
        {action === 'block' && <BlockPanel telegramId={u.key} blocked={blocked} reason={u.blocked_reason} since={u.blocked_at} onDone={done} />}
      </Reveal>
      <Tabs value={tab} onValueChange={(v) => setTab(v as typeof tab)}>
        <TabsList aria-label={t('users.tabs')}>
          <TabsTrigger value="subs">{t('users.subs.title')}</TabsTrigger>
          <TabsTrigger value="payments">{t('users.payments.title')}</TabsTrigger>
          <TabsTrigger value="awards">{t('common:awards.title')}</TabsTrigger>
        </TabsList>
        <TabsPages values={['subs', 'payments', 'awards']} value={tab} onValueChange={(v) => setTab(v as typeof tab)}>
          {tab === 'subs' && <Panel>{u.subscriptions.length > 0 ? <SubscriptionsTable telegramId={u.key} items={u.subscriptions} /> : <EmptyState title={t('users.subs.empty')} />}</Panel>}
          {tab === 'payments' && <Panel>{u.payments.length > 0 ? <PaymentsTable items={u.payments} /> : <EmptyState title={t('users.payments.empty')} />}</Panel>}
          {tab === 'awards' && <AwardPanel telegramId={u.key} timezone={u.timezone} created={u.created_at} />}
        </TabsPages>
      </Tabs>
    </>
  );
}
