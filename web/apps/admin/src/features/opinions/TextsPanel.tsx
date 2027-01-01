import { useTranslation } from '@anime-hub/i18n';
import { Button, Chip, EmptyState, Panel, SkeletonRows } from '@anime-hub/ui';
import { useState } from 'react';
import { ChipRow } from '../../shared/ChipRow';
import { SureButton } from '../../shared/SureButton';
import { type Filter, useApproveClean, useOverview, useTexts } from './hooks';
import styles from './Opinions.module.css';
import { TextCard } from './TextCard';

const PAGE = 20;
/** Больше API за раз не отдаёт; до остальных доходят, разобрав эти. */
const MAX = 200;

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
  return (
    <Panel title={t('opinions.review.title')} flow>
      <p className={styles.hint}>{t('opinions.review.hint')}</p>
      <ChipRow label={t('opinions.review.filter')}>
        {filters.map(([key, count]) => <Chip key={key} pressed={filter === key} count={count} onPressedChange={() => { setFilter(key); setLimit(PAGE); }}>{t(`opinions.review.${key}`)}</Chip>)}
      </ChipRow>
      {filter === 'draft' && clean > 0 && (
        <div><SureButton variant="ghost" loading={approve.isPending} labels={[t('opinions.review.approveClean', { count: clean }), t('opinions.review.approveSure', { count: clean })]} onConfirm={() => approve.mutate(undefined)} /></div>
      )}
      {texts.isPending && <SkeletonRows rows={4} aria-label={t('common.loading')} />}
      {texts.isError && <p role="alert">{t('opinions.review.error')}</p>}
      {texts.data && items.length === 0 && <EmptyState title={t('opinions.review.empty')} />}
      {items.map((item) => <TextCard key={`${item.title_id}-${item.lang}-${item.updated_at}`} item={item} />)}
      {texts.data && texts.data.total > items.length && limit < MAX && (
        <Button variant="ghost" loading={texts.isFetching} onClick={() => setLimit((n) => Math.min(MAX, n + PAGE))}>{t('opinions.review.more')}</Button>
      )}
    </Panel>
  );
}
