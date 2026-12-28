import { useTranslation } from '@anime-hub/i18n';
import { Badge, Bars, Stat } from '@anime-hub/ui';
import type { components } from '@anime-hub/api/site';
import type { CSSProperties } from 'react';
import { useTagLabel } from '../language';
import styles from './TitleSheet.module.css';

type Card = components['schemas']['TitleCard'];

/** Плитки фактов: оценка каталога, вид, год, серии (у манги — главы и тома). Нет ни одного факта — ничего. */
export function FactTiles({ card }: { card: Card }) {
  const { t, i18n } = useTranslation('site');
  const { title } = card;
  const num = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 });
  const tiles = [
    title.score != null ? { key: 'score', value: num.format(title.score), label: t('diary.facts.score') } : null,
    title.kind ? { key: 'kind', value: t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }), label: t('diary.facts.kind') } : null,
    title.year != null ? { key: 'year', value: String(title.year), label: t('diary.facts.year') } : null,
    title.episodes_total != null ? { key: 'eps', value: String(title.episodes_total), label: t('diary.facts.episodes') } : null,
    title.manga?.chapters_total != null ? { key: 'chapters', value: num.format(title.manga.chapters_total), label: t('diary.facts.chapters') } : null,
    title.manga?.volumes_total != null ? { key: 'volumes', value: num.format(title.manga.volumes_total), label: t('diary.facts.volumes') } : null,
  ].filter((x) => x !== null);
  if (tiles.length === 0) return null;
  return (
    <div className={styles.tiles}>
      {tiles.map((x) => <Stat key={x.key} compact tone="deep" label={x.label} value={x.value} />)}
    </div>
  );
}

/** Наши теги тайтла бейджами; у неразмеченного тайтла — ничего. */
export function TagBadges({ card }: { card: Card }) {
  const name = useTagLabel();
  if (card.tags.length === 0) return null;
  return <div className={styles.badges}>{card.tags.map((g) => <Badge key={g.key}>{name(g)}</Badge>)}</div>;
}

/** Уровни 0–3 нашей разметки с подписью, что это наша разметка, а не данные источника; у неразмеченного тайтла — ничего. */
export function LevelBars({ card }: { card: Card }) {
  const { t } = useTranslation('site');
  const name = useTagLabel();
  if (card.levels.length === 0) return null;
  return (
    <>
      <Bars aria-label={t('diary.facts.levels')} max={3} items={card.levels.map((l) => ({ key: l.key, label: name(l), value: l.level ?? 0, valueLabel: t('diary.facts.level', { level: l.level ?? 0 }) }))} />
      <p className={styles.pc}>{t('diary.facts.ours')}</p>
    </>
  );
}

/** Наша разметка в шторке: теги и уровни 0–3 с заголовками. У неразмеченного тайтла — ничего. Плитки фактов — отдельно (`FactTiles`), выше записи дневника. */
export function TitleMarkup({ card, style }: { card: Card; style?: CSSProperties }) {
  const { t } = useTranslation('site');
  if (card.tags.length === 0 && card.levels.length === 0) return null;
  return (
    <div className={styles.facts} style={style}>
      {card.tags.length > 0 && (
        <section>
          <h4>{t('diary.facts.tags')}</h4>
          <TagBadges card={card} />
        </section>
      )}
      {card.levels.length > 0 && (
        <section>
          <h4>{t('diary.facts.levels')}</h4>
          <LevelBars card={card} />
        </section>
      )}
    </div>
  );
}
