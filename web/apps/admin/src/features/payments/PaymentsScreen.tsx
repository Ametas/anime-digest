import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Chip, DataTable, EmptyState, Panel, Placeholder, SearchField, SkeletonRows, Stat, useDebounce } from '@anime-hub/ui';
import { useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router';
import { ChipRow } from '../../shared/ChipRow';
import { Cluster } from '../../shared/Cluster';
import { Tiles } from '../../shared/Tiles';
import { PAYMENT_STATUSES, type PaymentStatus, usePayments } from './usePayments';

const STATUS_TONE = { paid: 'ok', refunded: 'warn', failed: 'bad' } as const;

/** Раздел «Оплаты»: итоги, фильтры, поиск и список платежей. Возврат из веба не делаем (в вебе будет другая оплата): возвраты Stars остаются за ботом хаба. */
export function PaymentsScreen() {
  const { t } = useTranslation('admin');
  const { dateTime, number } = useFormat();
  const [text, setText] = useState('');
  const [status, setStatus] = useState<PaymentStatus>('all');
  const [params] = useSearchParams();
  const [anomaly, setAnomaly] = useState(params.get('anomaly') === '1');
  const navigate = useNavigate();
  const q = useDebounce(text.trim(), 300);
  const list = usePayments(q, status, anomaly);
  const items = list.data?.pages.flatMap((p) => p.items) ?? [];
  const totals = list.data?.pages[0]?.totals;

  return (
    <>
      <Tiles>
        <Stat label={t('payments.totals.count')} value={totals ? number(totals.count) : '—'} />
        <Stat label={t('payments.totals.paid')} value={totals ? number(totals.paid_stars) : '—'} hint={t('payments.stars')} />
        <Stat label={t('payments.totals.refunded')} value={totals ? number(totals.refunded_stars) : '—'} hint={t('payments.stars')} />
        <Stat label={t('payments.totals.anomalies')} value={totals ? number(totals.anomalies) : '—'} />
      </Tiles>
      <Panel title={t('payments.list.title')} flow>
        <SearchField compact value={text} onValueChange={setText} label={t('payments.search.label')} clearLabel={t('payments.search.clear')} placeholder={t('payments.search.placeholder')} />
        <ChipRow label={t('payments.filter.label')}>
          {PAYMENT_STATUSES.map((s) => (
            <Chip key={s} pressed={status === s} onPressedChange={() => setStatus(s)}>{t(`payments.filter.${s}`)}</Chip>
          ))}
          <Chip pressed={anomaly} onPressedChange={setAnomaly}>{t('payments.filter.anomaly')}</Chip>
        </ChipRow>
        {list.isPending && <SkeletonRows rows={5} aria-label={t('common.loading')} />}
        {list.isError && <p role="alert">{t('payments.error')}</p>}
        {list.data && items.length === 0 && <EmptyState title={t('payments.empty')}>{t('payments.emptyHint')}</EmptyState>}
        {items.length > 0 && (
          <DataTable
            aria-label={t('payments.list.title')}
            minWidth={680}
            columns={[
              { key: 'when', label: t('payments.col.when') },
              { key: 'payer', label: t('payments.col.payer') },
              { key: 'plan', label: t('payments.col.plan') },
              { key: 'amount', label: t('payments.col.amount'), numeric: true },
              { key: 'status', label: t('payments.col.status') },
            ]}
            rows={items.map((p) => ({
              key: String(p.id),
              dim: p.status !== 'paid',
              open: p.telegram_id != null,
              cells: [
                dateTime(p.created_at),
                p.telegram_id != null ? (
                  <Button key="u" variant="row" onClick={() => void navigate(`/users?u=${p.telegram_id}`)}>{p.username ? `@${p.username}` : p.telegram_id}</Button>
                ) : (p.username ? `@${p.username}` : '—'),
                p.plan_code ?? '—',
                `${number(p.amount)} ${p.currency}`,
                <Cluster key="s">
                  <Badge tone={STATUS_TONE[p.status as keyof typeof STATUS_TONE] ?? 'neutral'}>{t(`payments.status.${p.status}`, { defaultValue: p.status })}</Badge>
                  {p.anomaly && <Badge tone="bad">{p.anomaly}</Badge>}
                </Cluster>,
              ],
            }))}
          />
        )}
        {list.hasNextPage && <Button loading={list.isFetchingNextPage} onClick={() => void list.fetchNextPage()}>{t('payments.more')}</Button>}
      </Panel>
      <Placeholder title={t('payments.refund.title')} label={t('common.soon')}>{t('payments.refund.hint')}</Placeholder>
    </>
  );
}
