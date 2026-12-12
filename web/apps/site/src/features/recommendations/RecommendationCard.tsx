import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, useRise } from '@anime-hub/ui';
import { TitleCover, useOpenTitle } from '../diary';
import { useAddToDiary } from '../search';
import type { Recommendation } from './model';
import styles from './Recommendations.module.css';

/** Фраза «почему подходит»: из фактов API (совпавшие жанры и теги, продолжение чего), а не из текста модели. */
function useWhy() {
  const { t, i18n } = useTranslation('site');
  const list = new Intl.ListFormat(i18n.language, { style: 'long', type: 'conjunction' });
  return (r: Recommendation): string | null => {
    if (r.tag === 'sequel' && r.after) return t(r.in_progress ? 'recommendations.why.sequelWatching' : 'recommendations.why.sequel', { name: r.after.name });
    const parts = [
      r.similar_to.length > 0 ? t('recommendations.why.similar', { titles: list.format(r.similar_to) }) : null,
      r.matched_genres.length > 0 ? t('recommendations.why.genres', { genres: list.format(r.matched_genres) }) : null,
      // у тега-уровня подпись корзины («Фансервис: высокий») собираем здесь, как и все тексты
      r.matched_tags.length > 0 ? t('recommendations.why.tags', { tags: list.format(r.matched_tags.map((m) => (m.bucket ? t(`recommendations.tags.${m.bucket}`, { tag: m.ru }) : m.ru))) }) : null,
    ].filter(Boolean);
    if (parts.length > 0) return parts.join(' ');
    if ((r.title.score ?? 0) >= 7.5) return t('recommendations.why.score', { score: r.title.score?.toFixed(1) });
    return null;
  };
}

/** Одна карточка выдачи, как в ответе чата: номер, обложка, название (открывает шторку), оригинал и год, сюжет, «почему подходит», «В дневник». Одна и для бесплатного подбора, и для будущих ответов ИИ. */
export function RecommendationCard({ rec, index, best }: { rec: Recommendation; index: number; best: boolean }) {
  const { t } = useTranslation('site');
  const rise = useRise();
  const add = useAddToDiary();
  const { openTitle } = useOpenTitle();
  const why = useWhy()(rec);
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
  const inDiary = rec.tag === 'in_plans' || add.isSuccess;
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
          {inDiary
            ? <Badge className={styles.added}>{rec.tag === 'in_plans' ? t('recommendations.tag.planned') : t('recommendations.added')}</Badge>
            : <Button size="sm" className={styles.add} loading={add.isPending} onClick={() => add.mutate({ kind: 'title', id: title.id })}>{t('diary.preview.add')}</Button>}
        </div>
      </div>
    </li>
  );
}
