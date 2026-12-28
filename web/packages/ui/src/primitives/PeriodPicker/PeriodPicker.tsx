import clsx from 'clsx';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useState } from 'react';
import { Button } from '../Button';
import { Select } from '../Select';
import { covers, months, type Period, union, yearOf } from './period';
import styles from './PeriodPicker.module.css';

export interface PeriodPickerProps {
  value: Period | null;
  onValueChange: (value: Period) => void;
  /** Крайние годы, которые можно выбрать. */
  years: { from: number; to: number };
  /** Год, который виден справа, пока ничего не выбрано; по умолчанию — последний. */
  currentYear?: number;
  /** Язык названий месяцев. */
  locale: string;
  /** Названия четвертей года (у аниме — сезоны). Без них четвертей в календаре нет. */
  quarters?: readonly string[];
  labels: { firstYear: string; secondYear: string; wholeYear: string; earlier: string; later: string };
}

const QUARTERS = [0, 1, 2, 3];

function useMonthNames(locale: string) {
  const name = (month: number, style: 'short' | 'long') => new Intl.DateTimeFormat(locale, { month: style, timeZone: 'UTC' }).format(new Date(Date.UTC(2020, month - 1, 1))).replace('.', '');
  return { short: (month: number) => name(month, 'short'), full: (year: number, month: number) => `${name(month, 'long')} ${year}` };
}

interface CellProps {
  part: Period;
  value: Period | null;
  label: string;
  className?: string;
  onPick: (part: Period) => void;
  children: string;
}

/** Кнопка периода: месяц, четверть или год. Края диапазона ярче середины, но только у месяцев: иначе у одного края горело бы сразу три кнопки. */
function Cell({ part, value, label, className, onPick, children }: CellProps) {
  const edge = part.from === part.to && (value?.from === part.from || value?.to === part.to);
  return (
    <button type="button" className={clsx(styles.cell, className)} aria-label={label} aria-pressed={covers(value, part)} data-edge={edge ? '' : undefined} onClick={() => onPick(part)}>
      {children}
    </button>
  );
}

interface YearProps extends Pick<PeriodPickerProps, 'value' | 'locale' | 'quarters'> {
  year: number;
  onPick: (part: Period) => void;
}

/** Год: строка — четверть и три её месяца. */
function Year({ year, value, locale, quarters, onPick }: YearProps) {
  const name = useMonthNames(locale);
  const pick = { value, onPick };
  return (
    <div className={clsx(styles.year, quarters && styles.named)}>
      {QUARTERS.map((q) => (
        <div key={q} className={styles.quarter}>
          {quarters && <Cell {...pick} part={months(year, q * 3 + 1, q * 3 + 3)} label={`${quarters[q]} ${year}`} className={styles.name}>{quarters[q]!}</Cell>}
          {[1, 2, 3].map((m) => q * 3 + m).map((m) => <Cell key={m} {...pick} part={months(year, m)} label={name.full(year, m)}>{name.short(m)}</Cell>)}
        </div>
      ))}
    </div>
  );
}

/**
 * Двойной календарь для периода из месяцев. Первое нажатие выбирает один период — месяц, четверть или год; второе растягивает его до нового места,
 * третье начинает заново. Годы слева и справа выбираются отдельно, поэтому длинный диапазон не нужно долистывать.
 */
export function PeriodPicker({ value, onValueChange, years, currentYear, locale, quarters, labels }: PeriodPickerProps) {
  const last = Math.max(years.to, years.from + 1);
  const [shown, setShown] = useState<[number, number]>(() => {
    const right = Math.min(Math.max(value ? yearOf(value.to) : currentYear ?? last, years.from + 1), last);
    const left = value ? yearOf(value.from) : right - 1;
    return [Math.max(years.from, Math.min(left, right - 1)), right];
  });
  // первое нажатие ждёт второго; если значение тем временем сбросили снаружи, ждать нечего
  const [anchor, setAnchor] = useState<Period | null>(null);
  const [left, right] = shown;
  const pick = (part: Period) => {
    const extend = anchor !== null && value !== null;
    setAnchor(extend ? null : part);
    onValueChange(extend ? union(anchor, part) : part);
  };
  const shift = (by: number) => setShown([left + by, right + by]);
  const options = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => String(to - i)).map((y) => ({ value: y, label: y }));
  const year = { value, locale, quarters, onPick: pick };
  const whole = (y: number) => <Cell value={value} onPick={pick} part={months(y, 1, 12)} label={`${labels.wholeYear} ${y}`} className={styles.whole}>{labels.wholeYear}</Cell>;
  return (
    <div className={styles.picker}>
      <div className={styles.side}>
        <div className={styles.head}>
          <Button size="iconSm" variant="ghost" aria-label={labels.earlier} disabled={left <= years.from} onClick={() => shift(-1)}><ChevronLeft aria-hidden="true" size={18} /></Button>
          <Select hideLabel label={labels.firstYear} options={options(years.from, last - 1)} value={String(left)} onValueChange={(v) => setShown([Number(v), Math.max(right, Number(v) + 1)])} />
          {whole(left)}
        </div>
        <Year year={left} {...year} />
      </div>
      <div className={styles.side}>
        <div className={styles.head}>
          {whole(right)}
          <Select hideLabel label={labels.secondYear} options={options(years.from + 1, last)} value={String(right)} onValueChange={(v) => setShown([Math.min(left, Number(v) - 1), Number(v)])} />
          <Button size="iconSm" variant="ghost" aria-label={labels.later} disabled={right >= last} onClick={() => shift(1)}><ChevronRight aria-hidden="true" size={18} /></Button>
        </div>
        <Year year={right} {...year} />
      </div>
    </div>
  );
}
