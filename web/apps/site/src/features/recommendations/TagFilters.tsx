import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, Chip } from '@anime-hub/ui';
import { useState } from 'react';
import type { Facets, Filters } from './model';
import styles from './Recommendations.module.css';

/** Сколько тегов видно сразу; остальные — по кнопке. */
const SHOWN = 12;

/**
 * Фильтры по тегам каталога: нужные теги (все сразу), а под кнопкой «Уровни и исключения» — исключённые теги и уровни «низкий/высокий». Какие теги есть и сколько
 * у каждого тайтлов, говорит API; охват разметки показан строкой, потому что тайтлы без разметки при таком фильтре в выдачу не попадают.
 */
export function TagFilters({ facets, filters, set }: { facets: Facets; filters: Filters; set: (patch: Partial<Filters>) => void }) {
  const { t } = useTranslation('site');
  const { number } = useFormat();
  const [all, setAll] = useState(false);
  const [more, setMore] = useState(false);
  const flags = facets.tags.filter((o) => o.kind === 'flag');
  const levels = facets.tags.filter((o) => o.kind === 'level');
  if (flags.length === 0 && levels.length === 0) return null;
  const shown = all ? flags : flags.slice(0, SHOWN);
  const toggle = (arr: string[], key: string) => (arr.includes(key) ? arr.filter((x) => x !== key) : [...arr, key]);
  // тег не может быть и нужным, и исключённым: выбор в одном списке снимает его в другом
  const need = (key: string) => set({ tags: toggle(filters.tags, key), tagsNot: filters.tagsNot.filter((x) => x !== key) });
  const skip = (key: string) => set({ tagsNot: toggle(filters.tagsNot, key), tags: filters.tags.filter((x) => x !== key) });
  const level = (key: string, value: 'low' | 'high') => {
    const { [key]: current, ...rest } = filters.levels;
    set({ levels: current === value ? rest : { ...rest, [key]: value } });
  };
  return (
    <div className={styles.group}>
      <p className={styles.label}>{t('recommendations.tags.label')}</p>
      <div className={styles.chips}>
        {shown.map((o) => (
          <Chip key={o.key} pressed={filters.tags.includes(o.key)} onPressedChange={() => need(o.key)}>{o.ru}</Chip>
        ))}
        {flags.length > SHOWN && <Button variant="link" size="sm" onClick={() => setAll((v) => !v)}>{all ? t('recommendations.tags.less') : t('recommendations.tags.more')}</Button>}
        <Button variant="link" size="sm" onClick={() => setMore((v) => !v)}>{t('recommendations.tags.advanced')}</Button>
      </div>
      {more && (
        <>
          <p className={styles.label}>{t('recommendations.tags.levels')}</p>
          <div className={styles.chips}>
            {levels.map((o) => (
              <span key={o.key} className={styles.chips}>
                <Chip pressed={filters.levels[o.key] === 'low'} onPressedChange={() => level(o.key, 'low')}>{t('recommendations.tags.low', { tag: o.ru })}</Chip>
                <Chip pressed={filters.levels[o.key] === 'high'} onPressedChange={() => level(o.key, 'high')}>{t('recommendations.tags.high', { tag: o.ru })}</Chip>
              </span>
            ))}
          </div>
          <p className={styles.label}>{t('recommendations.tags.exclude')}</p>
          <div className={styles.chips}>
            {flags.map((o) => (
              <Chip key={o.key} pressed={filters.tagsNot.includes(o.key)} onPressedChange={() => skip(o.key)}>{o.ru}</Chip>
            ))}
          </div>
        </>
      )}
      {facets.tagged_titles < facets.visible_titles && (
        <p className={styles.pool}>{t('recommendations.tags.coverage', { tagged: number(facets.tagged_titles), total: number(facets.visible_titles) })}</p>
      )}
    </div>
  );
}
