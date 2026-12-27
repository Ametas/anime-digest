import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, Select } from '@anime-hub/ui';
import { useState } from 'react';
import { useMoney } from '../../shared/format';
import { EFFORTS } from '../arena/SettingsPanel';
import type { AdminError } from '../../api';
import { type BatchScope, useBatchPreview, useStartBatch, useTagsOverview } from './hooks';
import styles from './Tags.module.css';

const DEFAULT = 'default';

/**
 * Боевая разметка каталога пакетом (Batch API, половина цены, ответ компактный: только теги). Сначала «Оценить» показывает, сколько тайтлов уйдёт и
 * примерную цену, и только потом появляется кнопка запуска: случайно потратить сумму на весь каталог нельзя. Пустой «Сколько» — все неразмеченные.
 */
export function BatchForm() {
  const { t } = useTranslation('admin');
  const money = useMoney();
  const overview = useTagsOverview();
  const start = useStartBatch();
  const [model, setModel] = useState('');
  const [effort, setEffort] = useState('low');
  const [limit, setLimit] = useState('');
  const [media, setMedia] = useState<BatchScope['media']>('anime');
  const [vocab, setVocab] = useState<'v2' | 'v3'>('v2');
  const [sample, setSample] = useState('');
  // что именно оценено: смена любого поля сбрасывает оценку, запускать можно только оценённое
  const [asked, setAsked] = useState<string | null>(null);
  const models = overview.data?.models ?? [];
  const chosen = model || models[0] || '';
  const count = limit.trim() === '' ? null : Math.max(1, Math.floor(Number(limit)) || 1);
  const sampleHeads = sample.trim() === '' ? null : Math.max(1, Math.floor(Number(sample)) || 1);
  const scope: BatchScope = { media, vocab, sampleHeads };
  const key = `${chosen}|${effort}|${count ?? ''}|${media}|${vocab}|${sampleHeads ?? ''}`;
  const preview = useBatchPreview(chosen, count, scope, asked === key);
  const error = (start.error ?? (asked === key ? preview.error : null)) as AdminError | null;
  const effortOptions = [{ value: DEFAULT, label: t('arena.settings.default') }, ...EFFORTS.map((e) => ({ value: e, label: t(`arena.settings.effort.${e}`) }))];
  const p = asked === key ? preview.data : undefined;
  return (
    <section className={styles.batch} aria-label={t('tags.batch.title')}>
      <h3 className={styles.batchTitle}>{t('tags.batch.title')}</h3>
      <p className={styles.hint}>{t('tags.batch.hint')}</p>
      <p className={styles.hint}>{t('tags.batch.sampleHint')}</p>
      <div className={styles.form}>
        <Select
          label={t('tags.batch.media')}
          options={[{ value: 'anime', label: t('tags.batch.mediaAnime') }, { value: 'manga', label: t('tags.batch.mediaManga') }]}
          value={media}
          onValueChange={(v) => setMedia(v === 'manga' ? 'manga' : 'anime')}
        />
        <Select label={t('tags.start.model')} options={models.map((m) => ({ value: m, label: m }))} value={chosen} onValueChange={setModel} />
        <Select label={t('tags.start.effort')} options={effortOptions} value={effort} onValueChange={setEffort} />
        <Select
          label={t('tags.batch.vocab')}
          options={[{ value: 'v2', label: t('tags.batch.vocabV2') }, { value: 'v3', label: t('tags.batch.vocabV3') }]}
          value={vocab}
          onValueChange={(v) => setVocab(v === 'v3' ? 'v3' : 'v2')}
        />
        <Field label={t('tags.batch.sample')} type="number" min={1} value={sample} onChange={(e) => setSample(e.target.value)} placeholder={t('tags.batch.all')} />
        <Field label={t('tags.batch.limit')} type="number" min={1} value={limit} onChange={(e) => setLimit(e.target.value)} placeholder={t('tags.batch.all')} />
        <Button type="button" variant="ghost" loading={preview.isFetching} disabled={!chosen} onClick={() => setAsked(key)}>{t('tags.batch.estimate')}</Button>
        {p && (
          <>
            <>
              <p className={styles.hint}>{t('tags.batch.summary', { titles: p.titles, total: p.pending_total, cost: p.estimated_cost == null ? '—' : money(p.estimated_cost) })}</p>
              {p.given_up > 0 && <p className={styles.hint}>{t('tags.batch.givenUp', { count: p.given_up })}</p>}
            </>
            <Button
              type="button"
              loading={start.isPending}
              disabled={p.titles < 1}
              onClick={() => start.mutate({ model: chosen, effort: effort === DEFAULT ? null : effort, limit: count, scope })}
            >
              {t('tags.batch.go', { titles: p.titles })}
            </Button>
          </>
        )}
        {error && <p role="alert" className={styles.error}>{t('tags.start.error', { detail: error.message })}</p>}
      </div>
    </section>
  );
}
