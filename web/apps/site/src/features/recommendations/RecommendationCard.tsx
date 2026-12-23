import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, useRise } from '@anime-hub/ui';
import { useState } from 'react';
import { TitleCover, useOpenTitle } from '../diary';
import { CardActions } from './CardActions';
import { useDismiss, useRestore } from './hooks';
import type { Recommendation } from './model';
import { useWhy } from './useWhy';
import styles from './Recommendations.module.css';

/** Одна карточка выдачи, как в ответе чата: номер, обложка, название (открывает шторку), оригинал и год, сюжет, «почему подходит», «В дневник». Одна и для бесплатного подбора, и для будущих ответов ИИ. */
export function RecommendationCard({ rec, index, best }: { rec: Recommendation; index: number; best: boolean }) {
  const { t } = useTranslation('site');
  const rise = useRise();
  const dismiss = useDismiss();
  const restore = useRestore();
  const [hidden, setHidden] = useState(false);
  const { openTitle } = useOpenTitle();
  const why = useWhy().full(rec);
  const { title } = rec;
  const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
  const meta = [title.name_orig !== title.name ? title.name_orig : null, [kind, title.year].filter(Boolean).join(' · ')].filter(Boolean).join(' — ');
  // кнопка-название — прямой потомок колонки: так строка `data-row` сдвигает по наведению остальной текст, а растяжка кнопки не сжимается (base.css)
  const tag = [
    best && <Badge key="best" tone="ok">{t('recommendations.best')}</Badge>,
    rec.tag === 'prequel' && <Badge key="t" tone="lav">{t('recommendations.tag.prequel')}</Badge>,
    rec.tag === 'side_story' && <Badge key="t" tone="lav">{t('recommendations.tag.sideStory')}</Badge>,
    rec.tag === 'sequel' && <Badge key="t" tone="lav">{t('recommendations.tag.sequel')}</Badge>,
  ].filter(Boolean);
  if (hidden) {
    return (
      <li className={styles.hiddenCard}>
        <span>{t('recommendations.hidden.done', { name: title.name })}</span>
        <Button size="sm" variant="ghost" loading={restore.isPending} onClick={() => restore.mutate(title.id, { onSuccess: () => setHidden(false) })}>{t('recommendations.hidden.undo')}</Button>
      </li>
    );
  }
  return (
    <li {...rise} data-row className={styles.card}>
      <span className={styles.num} aria-hidden="true">{index + 1}</span>
      <TitleCover className={styles.cover} title={title} bare />
      <div className={styles.body}>
        <Button variant="row" className={styles.name} onClick={() => openTitle(title.id)}>{title.name}</Button>
        {tag.length > 0 && <div className={styles.tags}>{tag}</div>}
        {meta && <p className={styles.meta}>{meta}</p>}
        {rec.tags.length > 0 && (
          <div className={styles.tags} aria-label={t('recommendations.tags.of')}>
            {rec.tags.map((tag) => <Badge key={tag.key}>{tag.level == null ? tag.ru : t('recommendations.tags.level', { tag: tag.ru, level: tag.level })}</Badge>)}
          </div>
        )}
        {rec.synopsis && <p className={styles.synopsis}>{rec.synopsis}</p>}
        {why && <p className={styles.why}><b>{t('recommendations.whyLabel')}</b> {why}</p>}
        {rec.approximate && <p className={styles.meta}>{t('recommendations.approximate')}</p>}
        <div className={styles.foot}>
          {title.score != null && <span className={styles.score}>{t('recommendations.score', { value: title.score.toFixed(1) })}</span>}
          <CardActions rec={rec} dismissing={dismiss.isPending} onDismiss={() => dismiss.mutate(title.id, { onSuccess: () => setHidden(true) })} />
        </div>
      </div>
    </li>
  );
}
