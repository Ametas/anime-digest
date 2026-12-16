import { useTranslation } from '@anime-hub/i18n';
import { Badge, Bars, Stat } from '@anime-hub/ui';
import type { components } from '@anime-hub/api/site';
import type { CSSProperties } from 'react';
import styles from './TitleSheet.module.css';

type Card = components['schemas']['TitleCard'];

/**
 * Факты тайтла в шторке: плитки (оценка каталога, вид, год, серии), наши теги и уровни 0–3. Уровни — наша разметка, а не данные источника:
 * блок подписан и не показывается у неразмеченного тайтла. Один для шторки записи дневника и карточки каталога.
 */
export function TitleFacts({ card, style }: { card: Card; style?: CSSProperties }) {
  const { t, i18n } = useTranslation('site');
  const { title, tags, levels } = card;
  const num = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 });
  const tiles = [
    title.score != null ? { key: 'score', value: num.format(title.score), label: t('diary.facts.score') } : null,
    title.kind ? { key: 'kind', value: t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }), label: t('diary.facts.kind') } : null,
    title.year != null ? { key: 'year', value: String(title.year), label: t('diary.facts.year') } : null,
    title.episodes_total != null ? { key: 'eps', value: String(title.episodes_total), label: t('diary.facts.episodes') } : null,
  ].filter((x) => x !== null);
  return (
    <div className={styles.facts} style={style}>
      {tiles.length > 0 && (
        <div className={styles.tiles}>
          {tiles.map((x) => <Stat key={x.key} compact tone="deep" label={x.label} value={x.value} />)}
        </div>
      )}
      {tags.length > 0 && (
        <section>
          <h4>{t('diary.facts.tags')}</h4>
          <div className={styles.badges}>{tags.map((g) => <Badge key={g.key}>{g.ru}</Badge>)}</div>
        </section>
      )}
      {levels.length > 0 && (
        <section>
          <h4>{t('diary.facts.levels')}</h4>
          <Bars aria-label={t('diary.facts.levels')} max={3} items={levels.map((l) => ({ key: l.key, label: l.ru, value: l.level ?? 0, valueLabel: t('diary.facts.level', { level: l.level ?? 0 }) }))} />
          <p className={styles.pc}>{t('diary.facts.ours')}</p>
        </section>
      )}
    </div>
  );
}
