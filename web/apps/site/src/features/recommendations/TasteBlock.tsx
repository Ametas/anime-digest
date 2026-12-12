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
    tag: (x: Taste['typical_tags'][number]) => (x.bucket ? t(`recommendations.tags.${x.bucket}`, { tag: x.ru }) : x.ru),
  };
}

/**
 * «Что я знаю о вашем вкусе»: жанры и теги, которых в вашем дневнике заметно больше, чем в каталоге, и честная строка о том, насколько можно верить оценкам. Подбор строится
 * на том, что вы смотрите, поэтому здесь видно, правильно ли он вас понял: если привычного нет в списке, дело в данных, а не в порядке выдачи.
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
  const d = taste.data;
  if (!d || (d.typical_genres.length === 0 && d.typical_tags.length === 0)) return null;
  const row = (label: string, items: string[]) =>
    items.length > 0 && (
      <div className={styles.group}>
        <p className={styles.label}>{label}</p>
        <div className={styles.chips}>{items.map((x) => <Badge key={x}>{x}</Badge>)}</div>
      </div>
    );
  return (
    <section className={styles.panel} aria-label={t('recommendations.taste.title')}>
      <p className={styles.label}>{t('recommendations.taste.title')} · {t('recommendations.taste.basis', { count: d.signal_titles, franchises: d.franchises })}</p>
      {row(t('recommendations.taste.genres'), d.typical_genres.map((g) => g.name))}
      {row(t('recommendations.taste.tags'), d.typical_tags.map(tag))}
      <div className={styles.chips}>
        <Button size="sm" variant="ghost" loading={exporter.isPending} onClick={copy}>{t('recommendations.taste.export')}</Button>
        {copied && <span className={styles.pool} role="status">{t(copied === 'ok' ? 'recommendations.taste.copied' : 'recommendations.taste.copyFailed')}</span>}
      </div>
      <p className={styles.pool}>
        {d.fit.validation == null
          ? t('recommendations.taste.fitFew', { count: d.fit.rated_franchises })
          : t('recommendations.taste.fit', { trust: Math.round(d.fit.trust * 100), validation: number(Math.round(d.fit.validation * 100) / 100) })}
      </p>
    </section>
  );
}
