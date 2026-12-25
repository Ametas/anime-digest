import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Segmented } from '@anime-hub/ui';
import { useState } from 'react';
import { mediaOf, wordsFor } from '../media';
import { useAddToDiary } from '../search';
import type { Recommendation } from './model';
import styles from './Recommendations.module.css';

const RATINGS = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '10'] as const;

interface Props {
  rec: Recommendation;
  /** «Не интересно» нажато: карточка сворачивается (состояние держит она). */
  onDismiss: () => void;
  dismissing: boolean;
}

/**
 * Действия карточки: «В дневник» (в планы), «Уже смотрел» (сразу «просмотрено» с оценкой или без: профиль вкуса уточняется, тайтл уходит из выдачи) и «Не интересно»
 * (скрыть тайтл и франшизу навсегда, отменяется). Тайтл из «планов» уже в дневнике, ему действия не нужны.
 */
export function CardActions({ rec, onDismiss, dismissing }: Props) {
  const { t } = useTranslation('site');
  const add = useAddToDiary();
  const [picking, setPicking] = useState(false);
  const id = rec.title.id;
  const context = wordsFor(mediaOf(rec.title));
  if (rec.tag === 'in_plans') return <Badge className={styles.added}>{t('recommendations.tag.planned')}</Badge>;
  if (add.isSuccess) return <Badge className={styles.added}>{t('recommendations.added')}</Badge>;
  const watched = (rating?: number) => add.mutate({ kind: 'title', id, status: 'completed', rating });
  if (picking) {
    return (
      <div className={styles.rate}>
        <Segmented variant="pills" aria-label={t('recommendations.watched.rate', { context })} value="" onValueChange={(v) => watched(Number(v))} options={RATINGS.map((r) => ({ value: r, label: r }))} />
        <div className={styles.chips}>
          <Button size="sm" className={styles.add} loading={add.isPending} onClick={() => watched()}>{t('recommendations.watched.noRating')}</Button>
          <Button size="sm" variant="ghost" className={styles.add} onClick={() => setPicking(false)}>{t('recommendations.watched.cancel')}</Button>
        </div>
      </div>
    );
  }
  return (
    <>
      <Button size="sm" className={styles.add} loading={add.isPending} onClick={() => add.mutate({ kind: 'title', id })}>{t('diary.preview.add')}</Button>
      <Button variant="link" className={styles.quiet} onClick={() => setPicking(true)}>{t('recommendations.watched.button', { context })}</Button>
      <Button variant="link" className={styles.quiet} loading={dismissing} onClick={onDismiss}>{t('recommendations.dismiss.button')}</Button>
    </>
  );
}
