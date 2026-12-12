import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button } from '@anime-hub/ui';
import { useState } from 'react';
import { useRecTaste, useTasteExport } from './hooks';
import type { Taste } from './model';
import styles from './Recommendations.module.css';

/** Подпись признака: жанр как есть, тег — по названию, тег-уровень с корзиной («Фансервис: высокий»). */
function useLabels() {
  const { t } = useTranslation('site');
  return {
    tag: (x: Taste['loved_tags'][number]) => (x.bucket ? t(`recommendations.tags.${x.bucket}`, { tag: x.ru }) : x.ru),
  };
}

/**
 * «Что я знаю о вашем вкусе»: любимое и то, что не заходит, по вашему дневнику (жанры и теги каталога). Подбор строится на этом, поэтому здесь видно, правильно ли он
 * вас понял: если любимого нет в списке, дело во вкусе, а не в порядке выдачи.
 */
export function TasteBlock() {
  const { t } = useTranslation('site');
  const taste = useRecTaste();
  const exporter = useTasteExport();
  const [copied, setCopied] = useState<'ok' | 'fail' | null>(null);
  // выгрузку кладём в буфер обмена: её можно вставить в чат или файл, не скачивая
  const copy = () => exporter.mutate(undefined, { onSuccess: (json) => navigator.clipboard.writeText(json).then(() => setCopied('ok'), () => setCopied('fail')), onError: () => setCopied('fail') });
  const { tag } = useLabels();
  const { number } = useFormat();
  // корреляция предсказания с вашими оценками: две цифры после запятой, прочерк, пока тайтлов мало
  const fit = (v: number | null | undefined) => (v == null ? '—' : number(Math.round(v * 100) / 100));
  const d = taste.data;
  if (!d || (d.loved_genres.length === 0 && d.loved_tags.length === 0 && d.disliked_genres.length === 0 && d.disliked_tags.length === 0)) return null;
  const row = (label: string, items: string[]) =>
    items.length > 0 && (
      <div className={styles.group}>
        <p className={styles.label}>{label}</p>
        <div className={styles.chips}>{items.map((x) => <Badge key={x}>{x}</Badge>)}</div>
      </div>
    );
  return (
    <section className={styles.panel} aria-label={t('recommendations.taste.title')}>
      <p className={styles.label}>{t('recommendations.taste.title')} · {t('recommendations.taste.basis', { count: d.signal_titles })}</p>
      {row(t('recommendations.taste.lovedGenres'), d.loved_genres.map((g) => g.name))}
      {row(t('recommendations.taste.lovedTags'), d.loved_tags.map(tag))}
      {row(t('recommendations.taste.disliked'), [...d.disliked_genres.map((g) => g.name), ...d.disliked_tags.map(tag)])}
      <div className={styles.chips}>
        <Button size="sm" variant="ghost" loading={exporter.isPending} onClick={copy}>{t('recommendations.taste.export')}</Button>
        {copied && <span className={styles.pool} role="status">{t(copied === 'ok' ? 'recommendations.taste.copied' : 'recommendations.taste.copyFailed')}</span>}
      </div>
      {(d.fit.by_features != null || d.fit.by_similarity != null) && (
        <p className={styles.pool}>{t('recommendations.taste.fit', { features: fit(d.fit.by_features), similar: fit(d.fit.by_similarity) })}</p>
      )}
    </section>
  );
}
