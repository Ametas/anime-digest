import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, Chip, CloseIcon, Segmented, SettingsIcon } from '@anime-hub/ui';
import { useState } from 'react';
import { useTagLabel } from '../language';
import type { Media } from '../media';
import { FilterSheet } from './FilterSheet';
import { type Facets, type Filters, type Mood, narrowed, NEUTRAL, NO_LIMITS, toggled, withoutLevel } from './model';
import { TasteSheet } from './TasteSheet';
import styles from './Recommendations.module.css';

interface Active {
  key: string;
  label: string;
  off: Partial<Filters>;
}

/** Выбранные ограничения строкой чипов: видно, чем сужена выдача, и каждое снимается отдельно. */
function useActive(facets: Facets, f: Filters): Active[] {
  const { t } = useTranslation('site');
  const name = useTagLabel();
  const tag = (key: string) => name(facets.tags.find((o) => o.key === key) ?? { key, ru: key });
  return [
    ...(f.yearFrom ? [{ key: 'from', label: t('recommendations.filters.since', { year: f.yearFrom }), off: { yearFrom: '' } }] : []),
    ...(f.yearTo ? [{ key: 'to', label: t('recommendations.filters.until', { year: f.yearTo }), off: { yearTo: '' } }] : []),
    ...f.kinds.map((k) => ({ key: `k${k}`, label: t(`diary.kind.${k}`, { defaultValue: k.toUpperCase() }), off: { kinds: toggled(f.kinds, k) } })),
    ...f.genres.map((g) => ({ key: `g${g}`, label: facets.genres.find((x) => x.id === g)?.name ?? String(g), off: { genres: toggled(f.genres, g) } })),
    ...f.tags.map((k) => ({ key: `t${k}`, label: tag(k), off: { tags: toggled(f.tags, k) } })),
    ...f.tagsNot.map((k) => ({ key: `n${k}`, label: t('recommendations.filters.without', { tag: tag(k) }), off: { tagsNot: toggled(f.tagsNot, k) } })),
    ...Object.entries(f.levels).map(([k, v]) => ({ key: `l${k}`, label: t(`recommendations.tags.${v}`, { tag: tag(k) }), off: { levels: withoutLevel(f.levels, k) } })),
  ];
}

interface Props {
  media: Media;
  facets: Facets;
  filters: Filters;
  set: (patch: Partial<Filters>) => void;
  side: boolean;
  pool?: number;
}

/**
 * Управление подбором одной строкой: настроение на виду (его меняют чаще всего), остальное — в шторках «Фильтры» и «Мой вкус». Ниже — сколько тайтлов
 * подходит и чем выдача сужена.
 */
export function Toolbar({ media, facets, filters, set, side, pool }: Props) {
  const { t } = useTranslation('site');
  const { number } = useFormat();
  const [open, setOpen] = useState<'filters' | 'taste' | null>(null);
  const active = useActive(facets, filters);
  // шкала тона: «полегче» — «как обычно» — «помрачнее» (взаимоисключение видно из самой шкалы)
  const [first, ...rest] = facets.tones;
  const tones: (Mood | typeof NEUTRAL)[] = first ? [first, NEUTRAL, ...rest] : [];
  // без настроений (манга) панели не из чего быть: кнопка фильтров встаёт в строку состояния
  const moody = tones.length > 0 || facets.moods.length > 0;
  const openFilters = <Button size="sm" onClick={() => setOpen('filters')}><SettingsIcon />{active.length > 0 ? t('recommendations.filters.count', { count: active.length }) : t('recommendations.filters.label')}</Button>;
  const sheet = (name: 'filters' | 'taste') => ({ open: open === name, onOpenChange: (v: boolean) => setOpen(v ? name : null) });
  return (
    <section className={styles.control} aria-label={t('recommendations.toolbar')}>
      {moody && (
        <div data-glass className={styles.toolbar}>
          <div className={styles.moods} role="group" aria-label={t('recommendations.mood.label')}>
            {tones.length > 0 && <Segmented size="sm" aria-label={t('recommendations.mood.tone')} value={filters.tone} onValueChange={(tone) => set({ tone })} options={tones.map((m) => ({ value: m, label: t(`recommendations.mood.${m}`) }))} />}
            {facets.moods.map((m) => (
              <Chip key={m} size="sm" pressed={filters.moods.includes(m)} onPressedChange={() => set({ moods: toggled(filters.moods, m) })}>{t(`recommendations.mood.${m}`)}</Chip>
            ))}
          </div>
          <div className={styles.tools}>
            {media === 'anime' && <Button size="sm" variant="ghost" onClick={() => setOpen('taste')}>{t('recommendations.taste.open')}</Button>}
            {openFilters}
          </div>
        </div>
      )}
      <div className={styles.status}>
        {!moody && openFilters}
        <p className={styles.pool} aria-live="polite">{pool != null && t('recommendations.pool', { formatted: number(pool) })}</p>
        {active.map((a) => (
          <Button key={a.key} variant="ghost" size="sm" className={styles.active} aria-label={t('recommendations.filters.remove', { name: a.label })} onClick={() => set(a.off)}>{a.label}<CloseIcon /></Button>
        ))}
        {narrowed(filters) && pool !== 0 && <Button variant="link" size="sm" onClick={() => set(NO_LIMITS)}>{t('recommendations.empty.reset')}</Button>}
      </div>
      <FilterSheet {...sheet('filters')} media={media} facets={facets} filters={filters} set={set} side={side} pool={pool} />
      {media === 'anime' && <TasteSheet {...sheet('taste')} />}
    </section>
  );
}
