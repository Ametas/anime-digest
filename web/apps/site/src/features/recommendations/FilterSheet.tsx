import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Accordion, AccordionItem, Badge, Button, Chip, Segmented, Select, SettingRow, Sheet, Switch } from '@anime-hub/ui';
import { type ReactNode, useState } from 'react';
import { useTagLabel } from '../language';
import type { Media } from '../media';
import { type Facets, type Filters, narrowed, NO_LIMITS, toggled, withoutLevel, years } from './model';
import styles from './FilterSheet.module.css';

/** Сколько чипов видно в разделе сразу; остальные — по кнопке. */
const SHOWN = 18;
const ANY = '';
type Mode = 'need' | 'skip';
type LevelChoice = 'any' | 'low' | 'high';

interface Props {
  /** У манги нет признака «побочная»: этого правила для неё нет. */
  media: Media;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  facets: Facets;
  filters: Filters;
  set: (patch: Partial<Filters>) => void;
  /** Показывать ли побочные истории (уже с учётом настройки дневника). */
  side: boolean;
  /** Сколько тайтлов подходит сейчас; пока считается — пусто. */
  pool?: number;
}

/** Чипы раздела: первые `SHOWN` и выбранные из остальных, целиком — по кнопке. */
function Chips<T extends string | number>({ items, chosen, onToggle }: { items: { key: T; label: string }[]; chosen: readonly T[]; onToggle: (key: T) => void }) {
  const { t } = useTranslation('site');
  const [all, setAll] = useState(false);
  const shown = all ? items : items.filter((o, i) => i < SHOWN || chosen.includes(o.key));
  return (
    <div className={styles.chips}>
      {shown.map((o) => <Chip key={o.key} size="sm" pressed={chosen.includes(o.key)} onPressedChange={() => onToggle(o.key)}>{o.label}</Chip>)}
      {items.length > SHOWN && <Button variant="link" size="sm" onClick={() => setAll((v) => !v)}>{t(all ? 'recommendations.filters.less' : 'recommendations.filters.more', { count: items.length - shown.length })}</Button>}
    </div>
  );
}

/** Нужные и исключённые теги одним списком: переключатель сверху говорит, что делает нажатие. Тег не бывает нужным и исключённым сразу. */
function Tags({ facets, filters, set }: Pick<Props, 'facets' | 'filters' | 'set'>) {
  const { t } = useTranslation('site');
  const name = useTagLabel();
  const { number } = useFormat();
  const [mode, setMode] = useState<Mode>('need');
  const flags = facets.tags.filter((o) => o.kind === 'flag');
  const pick = (key: string) => set(mode === 'need'
    ? { tags: toggled(filters.tags, key), tagsNot: filters.tagsNot.filter((x) => x !== key) }
    : { tagsNot: toggled(filters.tagsNot, key), tags: filters.tags.filter((x) => x !== key) });
  return (
    <div className={styles.group}>
      <Segmented size="sm" className={styles.mode} aria-label={t('recommendations.tags.modeLabel')} value={mode} onValueChange={setMode} options={(['need', 'skip'] as const).map((m) => ({ value: m, label: t(`recommendations.tags.mode.${m}`) }))} />
      <Chips key={mode} items={flags.map((o) => ({ key: o.key, label: name(o) }))} chosen={mode === 'need' ? filters.tags : filters.tagsNot} onToggle={pick} />
      {facets.tagged_titles < facets.visible_titles && (
        <p className={styles.note}>{t('recommendations.tags.coverage', { tagged: number(facets.tagged_titles), total: number(facets.visible_titles) })}</p>
      )}
    </div>
  );
}

/**
 * Все условия подбора в одной шторке, разделами. Применяются сразу: внизу видно, сколько тайтлов подходит. Год, вид, жанры и теги сужают выдачу и
 * сбрасываются одной кнопкой; «что показывать» — правила, они остаются.
 */
export function FilterSheet({ media, open, onOpenChange, facets, filters, set, side, pool }: Props) {
  const { t } = useTranslation('site');
  const name = useTagLabel();
  const { number } = useFormat();
  const levels = facets.tags.filter((o) => o.kind === 'level');
  const flags = facets.tags.some((o) => o.kind === 'flag');
  const yearOptions = [{ value: ANY, label: t('recommendations.year.any') }, ...years(facets).map((y) => ({ value: String(y), label: String(y) }))];
  const level = (key: string, value: LevelChoice) => set({ levels: value === 'any' ? withoutLevel(filters.levels, key) : { ...filters.levels, [key]: value } });
  const counts = { year: Number(filters.yearFrom !== '') + Number(filters.yearTo !== '') + filters.kinds.length, genres: filters.genres.length, tags: filters.tags.length + filters.tagsNot.length, levels: Object.keys(filters.levels).length };
  const title = (key: string, count = 0): ReactNode => <span className={styles.title}>{t(`recommendations.filters.${key}`)}{count > 0 && <Badge tone="lav">{count}</Badge>}</span>;
  return (
    <Sheet
      open={open}
      onOpenChange={onOpenChange}
      size="narrow"
      title={t('recommendations.filters.label')}
      closeLabel={t('close', { ns: 'common' })}
      footer={
        <>
          {narrowed(filters) && <Button variant="ghost" onClick={() => set(NO_LIMITS)}>{t('recommendations.empty.reset')}</Button>}
          <Button variant="fill" onClick={() => onOpenChange(false)}>{pool == null ? t('recommendations.filters.apply') : t('recommendations.filters.show', { formatted: number(pool) })}</Button>
        </>
      }
    >
      <Accordion type="multiple" defaultValue={['year', 'genres', ...(counts.tags ? ['tags'] : []), ...(counts.levels ? ['levels'] : [])]}>
        <AccordionItem value="year" title={title('year', counts.year)}>
          <div className={styles.group}>
            <div className={styles.years}>
              <Select label={t('recommendations.year.from')} options={yearOptions} value={filters.yearFrom} onValueChange={(yearFrom) => set({ yearFrom })} />
              <Select label={t('recommendations.year.to')} options={yearOptions} value={filters.yearTo} onValueChange={(yearTo) => set({ yearTo })} />
            </div>
            <Chips items={facets.kinds.map((k) => ({ key: k, label: t(`diary.kind.${k}`, { defaultValue: k.toUpperCase() }) }))} chosen={filters.kinds} onToggle={(k) => set({ kinds: toggled(filters.kinds, k) })} />
          </div>
        </AccordionItem>
        <AccordionItem value="genres" title={title('genres', counts.genres)}>
          <Chips items={facets.genres.map((g) => ({ key: g.id, label: g.name }))} chosen={filters.genres} onToggle={(g) => set({ genres: toggled(filters.genres, g) })} />
        </AccordionItem>
        {flags && <AccordionItem value="tags" title={title('tags', counts.tags)}><Tags facets={facets} filters={filters} set={set} /></AccordionItem>}
        {levels.length > 0 && (
          <AccordionItem value="levels" title={title('levels', counts.levels)}>
            <ul className={styles.levels}>
              {levels.map((o) => (
                <li key={o.key}>
                  <span>{name(o)}</span>
                  <Segmented size="sm" aria-label={name(o)} value={filters.levels[o.key] ?? 'any'} onValueChange={(v) => level(o.key, v)} options={(['any', 'low', 'high'] as const).map((v) => ({ value: v, label: t(`recommendations.tags.levelChoice.${v}`) }))} />
                </li>
              ))}
            </ul>
          </AccordionItem>
        )}
        <AccordionItem value="rules" title={title('rules')}>
          {media === 'anime' && <SettingRow title={t('recommendations.rules.side')}><Switch aria-label={t('recommendations.rules.side')} checked={side} onCheckedChange={(v) => set({ side: v })} /></SettingRow>}
          <SettingRow title={t('recommendations.rules.prequels')}><Switch aria-label={t('recommendations.rules.prequels')} checked={filters.prequels} onCheckedChange={(prequels) => set({ prequels })} /></SettingRow>
          <SettingRow title={t('recommendations.rules.planned')}><Switch aria-label={t('recommendations.rules.planned')} checked={filters.planned} onCheckedChange={(planned) => set({ planned })} /></SettingRow>
        </AccordionItem>
      </Accordion>
    </Sheet>
  );
}
