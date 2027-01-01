import { useTranslation } from '@anime-hub/i18n';
import { Button, Chip, EmptyState, Panel, SkeletonRows } from '@anime-hub/ui';
import { useRef, useState } from 'react';
import { ChipRow } from '../../shared/ChipRow';
import { SureButton } from '../../shared/SureButton';
import { useSelection } from '../../shared/useSelection';
import { BulkBar } from './BulkBar';
import { type Filter, type Item, useApproveClean, useOverview, useTexts } from './hooks';
import styles from './Opinions.module.css';
import { TextCard } from './TextCard';

const PAGE = 20;
/** Больше API за раз не отдаёт; до остальных доходят, разобрав эти. */
const MAX = 200;

const keyOf = (i: Item) => `${i.title_id}-${i.lang}`;

/** Тексты по состояниям: прочитать, поправить, пустить на сайт или отправить на переписывание. */
export function TextsPanel() {
  const { t } = useTranslation('admin');
  const [filter, setFilter] = useState<Filter>('draft');
  const [limit, setLimit] = useState(PAGE);
  const overview = useOverview();
  const texts = useTexts(filter, limit);
  const approve = useApproveClean();
  const c = overview.data;
  const clean = c ? c.drafts - c.flagged : 0;
  const filters: [Filter, number | undefined][] = [['draft', c?.drafts], ['flagged', c?.flagged], ['approved', c?.approved], ['rejected', c?.rejected]];
  const items = texts.data?.items ?? [];
  const list = useRef<HTMLDivElement>(null);
  const [edited, setEdited] = useState<ReadonlySet<string>>(new Set());
  const mark = (key: string) => (on: boolean) => setEdited((was) => { const next = new Set(was); if (on) next.add(key); else next.delete(key); return next; });
  const { selected, pick, clear } = useSelection(list, items.map(keyOf).filter((k) => !edited.has(k)));
  return (
    <Panel title={t('opinions.review.title')} flow>
      <p className={styles.hint}>{t('opinions.review.hint')}</p>
      <ChipRow label={t('opinions.review.filter')}>
        {filters.map(([key, count]) => <Chip key={key} pressed={filter === key} count={count} onPressedChange={() => { setFilter(key); setLimit(PAGE); clear(); }}>{t(`opinions.review.${key}`)}</Chip>)}
      </ChipRow>
      {filter === 'draft' && clean > 0 && (
        <div><SureButton variant="ghost" loading={approve.isPending} labels={[t('opinions.review.approveClean', { count: clean }), t('opinions.review.approveSure', { count: clean })]} onConfirm={() => approve.mutate(undefined)} /></div>
      )}
      {texts.isPending && <SkeletonRows rows={4} aria-label={t('common.loading')} />}
      {texts.isError && <p role="alert">{t('opinions.review.error')}</p>}
      {texts.data && items.length === 0 && <EmptyState title={t('opinions.review.empty')} />}
      {items.length > 1 && <p className={styles.hint}>{t('opinions.bulk.hint')}</p>}
      <div ref={list} className={styles.list}>
        {items.map((item) => {
          const key = keyOf(item);
          return <TextCard key={`${key}-${item.updated_at}`} item={item} pick={key} selected={selected.includes(key)} onSelect={(range) => pick(key, range)} onEdited={mark(key)} />;
        })}
      </div>
      {texts.data && texts.data.total > items.length && limit < MAX && (
        <Button variant="ghost" loading={texts.isFetching} onClick={() => setLimit((n) => Math.min(MAX, n + PAGE))}>{t('opinions.review.more')}</Button>
      )}
      <BulkBar items={items.filter((i) => selected.includes(keyOf(i)))} filter={filter} onDone={clear} />
    </Panel>
  );
}
