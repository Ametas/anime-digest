import type { components } from '@anime-hub/api/admin';
import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, DataTable } from '@anime-hub/ui';

type Payment = components['schemas']['PaymentBrief'];

/** Платежи пользователя с пометкой возврата и аномалии (расхождение суммы, повтор и т. п. — текст приходит из API). */
export function PaymentsTable({ items }: { items: readonly Payment[] }) {
  const { t } = useTranslation('admin');
  const { dateTime, number } = useFormat();
  return (
    <DataTable
      aria-label={t('users.payments.title')}
      columns={[
        { key: 'when', label: t('users.payments.when') },
        { key: 'amount', label: t('users.payments.amount'), numeric: true },
        { key: 'status', label: t('users.payments.status') },
      ]}
      rows={items.map((p) => ({
        key: String(p.id),
        dim: !!p.refunded_at,
        cells: [
          dateTime(p.created_at),
          `${number(p.amount)} ${p.currency}`,
          <span key="s">
            <Badge tone={p.refunded_at ? 'warn' : 'ok'}>{p.refunded_at ? t('users.payments.refunded') : p.status}</Badge>
            {p.anomaly && <Badge tone="bad">{p.anomaly}</Badge>}
          </span>,
        ],
      }))}
    />
  );
}
