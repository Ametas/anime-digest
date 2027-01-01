import { useTranslation } from '@anime-hub/i18n';
import { Button, Chip, Field, Panel, Select } from '@anime-hub/ui';
import { useState } from 'react';
import type { AdminError } from '../../api';
import { ChipRow } from '../../shared/ChipRow';
import { useMoney } from '../../shared/format';
import { type Order, useOverview, usePreview, useStart } from './hooks';
import styles from './Opinions.module.css';

const LANGS = ['ru', 'en'];
/** Пробный запуск: столько текстов не жалко ни денег, ни времени на чтение. */
const TRIAL = '5';

/** Запуск: модель, сколько популярных тайтлов и языки. Запустить можно только то, что оценено; смена любого поля сбрасывает оценку. */
export function StartPanel() {
  const { t } = useTranslation('admin');
  const money = useMoney(2);
  const overview = useOverview();
  const start = useStart();
  const [model, setModel] = useState('');
  const [media, setMedia] = useState<'anime' | 'manga'>('anime');
  const [limit, setLimit] = useState(TRIAL);
  const [langs, setLangs] = useState(LANGS);
  const [asked, setAsked] = useState<Order | null>(null);
  const models = overview.data?.models ?? [];
  const order: Order = { model: model || models[0] || '', limit: Number(limit), langs, media };
  const fresh = JSON.stringify(asked) === JSON.stringify(order);
  const preview = usePreview(fresh ? asked : null);
  const p = fresh ? preview.data : undefined;
  const error = (start.error ?? (fresh ? preview.error : null)) as AdminError | null;
  const toggle = (lang: string) => setLangs((v) => LANGS.filter((l) => (l === lang ? !v.includes(l) : v.includes(l))));
  return (
    <Panel title={t('opinions.start.title')} flow>
      <p className={styles.hint}>{t('opinions.start.hint')}</p>
      {overview.data && models.length === 0 && <p role="alert" className={styles.error}>{t('opinions.start.noModels')}</p>}
      <div className={styles.form}>
        <Select label={t('opinions.start.model')} options={models.map((m) => ({ value: m, label: m }))} value={order.model} onValueChange={setModel} />
        <Select
          label={t('opinions.start.media')}
          options={[{ value: 'anime', label: t('opinions.start.anime') }, { value: 'manga', label: t('opinions.start.manga') }]}
          value={media}
          onValueChange={(v) => setMedia(v === 'manga' ? 'manga' : 'anime')}
        />
        <Field label={t('opinions.start.limit')} type="number" min={1} max={overview.data?.max_titles} value={limit} onChange={(e) => setLimit(e.target.value)} />
        <ChipRow label={t('opinions.start.langs')}>
          {LANGS.map((l) => <Chip key={l} pressed={langs.includes(l)} onPressedChange={() => toggle(l)}>{t(`opinions.langs.${l}`)}</Chip>)}
        </ChipRow>
        <Button type="button" variant="ghost" loading={preview.isFetching} disabled={!order.model || langs.length === 0} onClick={() => setAsked(order)}>{t('opinions.start.estimate')}</Button>
      </div>
      {p && (
        <div className={styles.form}>
          <p className={styles.hint}>{t('opinions.start.summary', { titles: p.titles, pending: p.pending_titles, texts: p.texts, cost: money(p.estimated_cost) })}</p>
          <Button type="button" loading={start.isPending} disabled={p.texts < 1} onClick={() => start.mutate(order, { onSuccess: () => setAsked(null) })}>{t('opinions.start.go', { texts: p.texts })}</Button>
        </div>
      )}
      {error && <p role="alert" className={styles.error}>{t('opinions.start.error', { detail: error.message })}</p>}
    </Panel>
  );
}
