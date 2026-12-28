/** Период из месяцев `YYYY-MM`, оба включительно. Один месяц — `from` равен `to`. */
export interface Period {
  from: string;
  to: string;
}

const pad = (n: number) => String(n).padStart(2, '0');

/** Месяцы года с `first` по `last` (1–12). */
export const months = (year: number, first: number, last = first): Period => ({ from: `${year}-${pad(first)}`, to: `${year}-${pad(last)}` });

export const yearOf = (month: string) => Number(month.slice(0, 4));

/** Наименьший период, в который входят оба. */
export const union = (a: Period, b: Period): Period => ({ from: a.from < b.from ? a.from : b.from, to: a.to > b.to ? a.to : b.to });

export const covers = (period: Period | null, part: Period) => period !== null && period.from <= part.from && period.to >= part.to;
