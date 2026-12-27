import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Chip, EmptyState, Field, Panel, SkeletonRows } from '@anime-hub/ui';
import { useState } from 'react';
import type { AdminError } from '../../api';
import { useNextToReview, useSaveReview } from './hooks';
import styles from './Tags.module.css';

type Item = NonNullable<ReturnType<typeof useNextToReview>['data']>['items'][number];

/** Карточка тайтла: отметьте неверные теги и напишите, чего не хватает; неотмеченные считаются верными. */
function Card({ runId, item }: { runId: number; item: Item }) {
  const { t } = useTranslation('admin');
  const save = useSaveReview(runId);
  const [wrong, setWrong] = useState<string[]>([]);
  const [missing, setMissing] = useState('');
  const error = save.error as AdminError | null;
  const toggle = (tag: string) => setWrong((w) => (w.includes(tag) ? w.filter((x) => x !== tag) : [...w, tag]));
  const label = (tag: Item['tags'][number]) => (tag.level == null ? tag.ru : `${tag.ru}: ${tag.level}`);
  return (
    <div className={styles.card}>
      <header className={styles.cardHead}>
        <h4 className={styles.name}>{item.name}</h4>
        <span className={styles.orig}>{[item.name_orig, item.year, item.kind].filter(Boolean).join(' · ')}</span>
        {item.in_diary && <Badge tone="lav">{t('tags.review.inDiary')}</Badge>}
      </header>
      {item.genres.length > 0 && <p className={styles.meta}>{t('tags.review.genres', { genres: item.genres.join(', ') })}</p>}
      {item.description && <p className={styles.desc}>{item.description}</p>}
      {item.error && <p role="alert" className={styles.error}>{t('tags.review.failed', { error: item.error })}</p>}
      {item.unknown && <p className={styles.meta}>{t('tags.review.unknown')}</p>}
      {item.vibe && <p className={styles.vibe}>{item.vibe}</p>}
      {item.extra.length > 0 && <p className={styles.meta}>{t('tags.review.extra', { words: item.extra.join(', ') })}</p>}
      {item.tags.length > 0 && (
        <>
          <p className={styles.hint}>{t('tags.review.hint')}</p>
          <div className={styles.chips}>
            {item.tags.map((tag) => (
              <Chip key={tag.tag} pressed={wrong.includes(tag.tag)} onPressedChange={() => toggle(tag.tag)} aria-label={t('tags.review.mark', { tag: label(tag) })} title={tag.confidence == null || tag.source == null ? undefined : t('tags.review.sure', { percent: Math.round(tag.confidence * 100), source: t(`tags.review.source.${tag.source}`) })}>
                {label(tag)}{tag.source === 'memory' ? ' ·' : ''}
              </Chip>
            ))}
          </div>
        </>
      )}
      <Field multiline label={t('tags.review.missing')} value={missing} onChange={(e) => setMissing(e.target.value)} maxLength={500} rows={2} />
      {error && <p role="alert" className={styles.error}>{t('tags.start.error', { detail: error.message })}</p>}
      <Button loading={save.isPending} onClick={() => save.mutate({ titleId: item.title_id, wrong, missing: missing.trim() || null })}>{t('tags.review.save')}</Button>
    </div>
  );
}

/** Проверка прогона по одному тайтлу: сначала знакомые из дневника. */
export function ReviewPanel({ runId }: { runId: number }) {
  const { t } = useTranslation('admin');
  const q = useNextToReview(runId);
  const item = q.data?.items[0];
  return (
    <Panel title={t('tags.review.title', { id: runId })} aside={q.data ? t('tags.review.progress', { done: q.data.reviewed, total: q.data.total }) : undefined} flow>
      {q.isPending && <SkeletonRows rows={3} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('arena.loadFailed')}</p>}
      {q.data && !item && <EmptyState title={q.data.total === 0 ? t('tags.review.empty') : t('tags.review.allDone')} />}
      {item && <Card key={item.title_id} runId={runId} item={item} />}
    </Panel>
  );
}
