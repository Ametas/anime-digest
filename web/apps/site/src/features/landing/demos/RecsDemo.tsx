import { useTranslation } from '@anime-hub/i18n';
import { Badge, Segmented } from '@anime-hub/ui';
import { type CSSProperties, useState } from 'react';
import styles from '../Demos.module.css';
import { SampleCover } from './SampleCover';

type Tone = 'light' | 'any' | 'dark';
interface Rec { name: string; reason: string; tone: Tone; match: number }

/** Подбор с объяснением: тон поднимает подходящие тайтлы наверх, порядок остальных не меняется. */
export function RecsDemo() {
  const { t, i18n } = useTranslation('site');
  const percent = new Intl.NumberFormat(i18n.language, { style: 'percent' });
  const recs = t('landing.features.recs.items', { returnObjects: true }) as Rec[];
  const [tone, setTone] = useState<Tone>('any');
  const order = tone === 'any' ? recs : [...recs].sort((a, b) => Number(b.tone === tone) - Number(a.tone === tone));
  return (
    <div className={styles.stack}>
      <Segmented
        className={styles.fit}
        size="sm"
        value={tone}
        onValueChange={setTone}
        aria-label={t('landing.features.recs.tone')}
        options={(['light', 'any', 'dark'] as const).map((value) => ({ value, label: t(`landing.features.recs.${value}`) }))}
      />
      <ol className={styles.rows} key={tone}>
        {order.map((r, i) => (
          <li key={r.name} className={styles.row} style={{ '--i': i } as CSSProperties}>
            <SampleCover name={r.name} />
            <div className={styles.rowText}>
              <b>{r.name}</b>
              <small>{t('landing.features.recs.why', { reason: r.reason })}</small>
            </div>
            <Badge tone="lav">{percent.format(r.match / 100)}</Badge>
          </li>
        ))}
      </ol>
      <p className={styles.sample}>{t('landing.features.sample')}</p>
    </div>
  );
}
