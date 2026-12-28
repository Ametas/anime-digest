import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, useRise } from '@anime-hub/ui';
import { useState } from 'react';
import { useTagLabel } from '../language';
import { mediaOf, wordsFor } from '../media';
import { TitleCover, useOpenTitle } from '../diary';
import { CardActions } from './CardActions';
import { useDismiss, useRestore } from './hooks';
import type { Recommendation } from './model';
import { useWhy } from './useWhy';
import styles from './Recommendations.module.css';

/** Сколько тегов влезает на карточку, не превращая её в облако слов. */
const TAGS_SHOWN = 4;

/** Одна карточка выдачи: обложка, название (открывает шторку), вид, год и оценка, «почему подходит», сюжет, несколько тегов и действия. Первая крупнее остальных. */
export function RecommendationCard({ rec, best }: { rec: Recommendation; best: boolean }) {
  const { t } = useTranslation('site');
  const rise = useRise();
  const dismiss = useDismiss();
  const restore = useRestore();
  const [hidden, setHidden] = useState(false);
  const { openTitle } = useOpenTitle();
  const why = useWhy().full(rec);
  const name = useTagLabel();
  const { title } = rec;
  const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
  const meta = [kind, title.year, title.name_orig !== title.name ? title.name_orig : null].filter(Boolean).join(' · ');
  // уровни («Фансервис: 3») новичку ничего не говорят: на карточке только сами признаки
  const flags = rec.tags.filter((tag) => tag.level == null).slice(0, TAGS_SHOWN);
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
        <span>{t('recommendations.hidden.done', { name: title.name, context: wordsFor(mediaOf(title)) })}</span>
        <Button size="sm" variant="ghost" loading={restore.isPending} onClick={() => restore.mutate(title.id, { onSuccess: () => setHidden(false) })}>{t('recommendations.hidden.undo')}</Button>
      </li>
    );
  }
  return (
    <li {...rise} data-row data-glass data-best={best || undefined} className={styles.card}>
      <TitleCover className={styles.cover} title={title} bare />
      <div className={styles.body}>
        <Button variant="row" className={styles.name} onClick={() => openTitle(title.id)}>{title.name}</Button>
        {tag.length > 0 && <div className={styles.tags}>{tag}</div>}
        <p className={styles.meta}>
          {title.score != null && <b className={styles.score} aria-label={t('recommendations.score', { value: title.score.toFixed(1) })}>{title.score.toFixed(1)}</b>}
          {meta}
        </p>
        {why && <p className={styles.why}><span className={styles.sr}>{t('recommendations.whyLabel')} </span>{why}</p>}
        {rec.synopsis && <p className={styles.synopsis}>{rec.synopsis}</p>}
        {flags.length > 0 && <div className={styles.tags} aria-label={t('recommendations.tags.of')}>{flags.map((tag) => <Badge key={tag.key}>{name(tag)}</Badge>)}</div>}
        {rec.approximate && <p className={styles.meta}>{t('recommendations.approximate')}</p>}
        <div className={styles.foot}>
          <CardActions rec={rec} dismissing={dismiss.isPending} onDismiss={() => dismiss.mutate(title.id, { onSuccess: () => setHidden(true) })} />
        </div>
      </div>
    </li>
  );
}
