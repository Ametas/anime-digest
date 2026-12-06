import { useTranslation } from '@anime-hub/i18n';
import { Button, Select } from '@anime-hub/ui';
import { useState } from 'react';
import { usePutFranchiseSource, usePutTitleSource } from './hooks';
import styles from './TitleSheet.module.css';

/** Пустое значение выбора: общий приоритет источников каталога. */
export const COMMON_SOURCE = '';

interface Props {
  titleId: number;
  sources: readonly { code: string; name: string }[];
  /** Выбранный для тайтла источник; `null` — общий приоритет. */
  chosen: string | null;
}

/**
 * Смена источника данных тайтла (как «Изм.» у подписи источников в боте): название, обложка и описание берутся из выбранного источника.
 * После выбора API может предложить применить его ко всей франшизе; применяется только по явному согласию. Если у источника нет данных
 * об этом тайтле, выбор сохраняется, а показаны общие. Источник у тайтла один — выбор виден, но недоступен, с пояснением.
 */
export function SourcePicker({ titleId, sources, chosen }: Props) {
  const { t } = useTranslation('site');
  const put = usePutTitleSource();
  const apply = usePutFranchiseSource();
  const [dismissed, setDismissed] = useState(false);
  const result = put.data;
  const offer = !dismissed && !apply.data ? result?.franchise : null;
  const options = [{ value: COMMON_SOURCE, label: t('diary.source.common') }, ...sources.map((s) => ({ value: s.code, label: s.name }))];
  const choose = (value: string) => {
    setDismissed(false);
    apply.reset();
    put.mutate({ titleId, source: value === COMMON_SOURCE ? null : value });
  };
  return (
    <div className={styles.source}>
      <Select label={t('diary.source.label')} hideLabel options={options} value={put.isPending ? (put.variables.source ?? COMMON_SOURCE) : (result ? (result.source ?? COMMON_SOURCE) : (chosen ?? COMMON_SOURCE))} disabled={put.isPending || sources.length < 2} onValueChange={choose} />
      {sources.length < 2 && <p className={styles.pc}>{t('diary.source.single')}</p>}
      {result && result.source != null && !result.has_data && <p role="status" className={styles.pc}>{t('diary.source.noData')}</p>}
      {offer && (
        <div role="group" aria-label={t('diary.source.offerTitle')} className={styles.offer}>
          <p className={styles.pc}>{t('diary.source.offer', { count: offer.titles })}</p>
          <div className={styles.linkActs}>
            <Button variant="fill" size="sm" loading={apply.isPending} onClick={() => apply.mutate({ id: offer.id, source: result?.source ?? null })}>{t('diary.source.apply')}</Button>
            <Button size="sm" onClick={() => setDismissed(true)}>{t('diary.source.skip')}</Button>
          </div>
        </div>
      )}
      {apply.data && <p role="status" className={styles.pc}>{t('diary.source.applied', { count: apply.data.updated, missing: apply.data.missing })}</p>}
      {(put.isError || apply.isError) && <p role="alert" className={styles.pc}>{t('diary.source.error')}</p>}
    </div>
  );
}
