import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, DownIcon, type Period, PeriodPicker, Popover } from '@anime-hub/ui';
import { useState } from 'react';
import type { Media } from '../media';
import { quarterOf } from './choice';
import styles from './Catalog.module.css';

type YearSpan = components['schemas']['YearSpan'];

/** Сезоны бывают у аниме; у манги четверти года ничего не значат. */
function useQuarters(media: Media) {
  const { t } = useTranslation('site');
  return media === 'anime' ? t('catalog.filter.quarters', { returnObjects: true }) as string[] : undefined;
}

/** «Зима 2027», «2020 — 2022», «июль 2026 — март 2027». */
function usePeriodName(quarters: string[] | undefined) {
  const { i18n } = useTranslation('site');
  const month = (m: string) => `${new Intl.DateTimeFormat(i18n.language, { month: 'long', timeZone: 'UTC' }).format(new Date(`${m}-01T00:00:00Z`))} ${m.slice(0, 4)}`;
  return (period: Period) => {
    const { from, to } = period;
    const quarter = quarterOf(period);
    if (quarters && quarter !== null) return `${quarters[quarter]} ${from.slice(0, 4)}`;
    const whole = from.endsWith('-01') && to.endsWith('-12');
    const [first, last] = whole ? [from.slice(0, 4), to.slice(0, 4)] : [month(from), month(to)];
    return first === last ? first : `${first} — ${last}`;
  };
}

/** Когда вышло: двойной календарь у кнопки. Один период или диапазон; применяется кнопкой, потому что диапазон — это два нажатия. */
export function PeriodFilter({ media, years, currentYear, chosen, onApply }: { media: Media; years: YearSpan; currentYear: number; chosen: Period | null; onApply: (period: Period | null) => void }) {
  const { t, i18n } = useTranslation('site');
  const quarters = useQuarters(media);
  const name = usePeriodName(quarters);
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState(chosen);
  const toggle = (next: boolean) => { setOpen(next); setDraft(chosen); };
  // смена года в шапке только листает календарь: пока период не выбран, показывать нечего
  const same = draft?.from === chosen?.from && draft?.to === chosen?.to;
  return (
    <Popover
      size="wide"
      label={t('catalog.filter.period')}
      open={open}
      onOpenChange={toggle}
      trigger={<Button variant={chosen ? 'fill' : 'outline'}>{chosen ? name(chosen) : t('catalog.filter.period')}<DownIcon /></Button>}
      footer={
        <>
          <span role="status" className={styles.chosen}>{draft ? name(draft) : t(`catalog.filter.pick.${media}`)}</span>
          {draft && <Button size="sm" variant="ghost" onClick={() => setDraft(null)}>{t('catalog.filter.clear')}</Button>}
          <Button size="sm" variant="fill" disabled={same} onClick={() => { setOpen(false); onApply(draft); }}>{t('catalog.filter.show')}</Button>
        </>
      }
    >
      <PeriodPicker value={draft} onValueChange={setDraft} years={years} currentYear={currentYear} locale={i18n.language} quarters={quarters} labels={t('catalog.filter.calendar', { returnObjects: true }) as Record<'firstYear' | 'secondYear' | 'wholeYear' | 'earlier' | 'later', string>} />
    </Popover>
  );
}
