import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, EmptyState, Sheet, SkeletonRows, toast } from '@anime-hub/ui';
import { useRecTaste, useTasteExport } from './hooks';
import type { Taste } from './model';
import styles from './FilterSheet.module.css';

/** Подпись признака: жанр как есть, тег — по названию, тег-уровень с корзиной («Фансервис: высокий»). */
function useTagLabel() {
  const { t } = useTranslation('site');
  return (x: Taste['typical_tags'][number]) => (x.bucket ? t(`recommendations.tags.${x.bucket}`, { tag: x.ru }) : x.ru);
}

function Known({ taste }: { taste: Taste }) {
  const { t } = useTranslation('site');
  const { number } = useFormat();
  const exporter = useTasteExport();
  const tag = useTagLabel();
  // выгрузку кладём в буфер обмена: её можно вставить в чат или файл, не скачивая
  const failed = () => toast.error(t('recommendations.taste.copyFailed'));
  const copy = () => exporter.mutate(undefined, { onSuccess: (json) => navigator.clipboard.writeText(json).then(() => toast.success(t('recommendations.taste.copied')), failed), onError: failed });
  const row = (title: string, items: string[]) => items.length > 0 && (
    <section className={styles.known}><h3>{title}</h3><div className={styles.chips}>{items.map((x) => <Badge key={x}>{x}</Badge>)}</div></section>
  );
  return (
    <div className={styles.group}>
      <p className={styles.note}>{t('recommendations.taste.basis', { count: taste.signal_titles, franchises: taste.franchises })}</p>
      {row(t('recommendations.taste.genres'), taste.typical_genres.map((g) => g.name))}
      {row(t('recommendations.taste.tags'), taste.typical_tags.map(tag))}
      <p className={styles.note}>
        {taste.fit.validation == null
          ? t('recommendations.taste.fitFew', { count: taste.fit.rated_franchises })
          : t('recommendations.taste.fit', { trust: Math.round(taste.fit.trust * 100), validation: number(Math.round(taste.fit.validation * 100) / 100) })}
      </p>
      <Button size="sm" variant="ghost" className={styles.mode} loading={exporter.isPending} onClick={copy}>{t('recommendations.taste.export')}</Button>
    </div>
  );
}

/**
 * «Что я знаю о вашем вкусе»: жанры и теги, которых в вашем дневнике заметно больше, чем в каталоге, и честная строка о том, насколько можно верить оценкам. Подбор
 * строится на том, что вы смотрите, поэтому здесь видно, правильно ли он вас понял.
 */
export function TasteSheet({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const { t } = useTranslation('site');
  const { data, isPending } = useRecTaste();
  const known = data && (data.typical_genres.length > 0 || data.typical_tags.length > 0);
  return (
    <Sheet open={open} onOpenChange={onOpenChange} size="narrow" title={t('recommendations.taste.title')} closeLabel={t('close', { ns: 'common' })}>
      {known ? <Known taste={data} /> : isPending ? <SkeletonRows rows={4} aria-label={t('recommendations.loading')} /> : <EmptyState title={t('recommendations.taste.none')} />}
    </Sheet>
  );
}
