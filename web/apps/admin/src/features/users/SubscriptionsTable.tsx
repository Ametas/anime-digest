import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, DataTable, toast } from '@anime-hub/ui';
import { useState } from 'react';
import type { components } from '@anime-hub/api/admin';
import { useRevoke } from './useUser';

type Subscription = components['schemas']['SubscriptionInfo'];

/** Подписки пользователя. Отзыв в два шага: первый клик просит подтверждения, второй отзывает. */
export function SubscriptionsTable({ telegramId, items }: { telegramId: number; items: readonly Subscription[] }) {
  const { t } = useTranslation('admin');
  const { date } = useFormat();
  const revoke = useRevoke(telegramId);
  const [confirm, setConfirm] = useState<number | null>(null);

  const onRevoke = (id: number) => {
    if (confirm !== id) { setConfirm(id); return; }
    revoke.mutate(id, {
      onSuccess: (r) => { setConfirm(null); if (r.telegram_cancel_required) toast.info(t('users.subs.cancelInTelegram')); else toast.success(t('users.subs.revoked')); },
      onError: () => toast.error(t('users.subs.failed')),
    });
  };

  return (
    <DataTable
      aria-label={t('users.subs.title')}
      columns={[
        { key: 'plan', label: t('users.subs.plan') },
        { key: 'source', label: t('users.subs.source') },
        { key: 'until', label: t('users.subs.until') },
        { key: 'status', label: t('users.subs.status') },
        { key: 'act', label: '' },
      ]}
      rows={items.map((s) => ({
        key: String(s.id),
        dim: s.status !== 'active',
        cells: [
          s.plan_code,
          s.source,
          s.ends_at ? date(s.ends_at) : t('users.subs.noEnd'),
          <Badge key="b" tone={s.status === 'active' ? 'ok' : 'off'}>{s.status}</Badge>,
          s.status === 'active' ? <Button key="r" variant="danger" size="sm" loading={revoke.isPending && confirm === s.id} onClick={() => onRevoke(s.id)}>{confirm === s.id ? t('users.subs.confirm') : t('users.subs.revoke')}</Button> : null,
        ],
      }))}
    />
  );
}
