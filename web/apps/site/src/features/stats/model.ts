/** Минуты → «Д д Ч ч»: примерное время просмотра крупными единицами (сутки, часы); меньше часа — минуты. */
export function splitMinutes(minutes: number): { days: number; hours: number; minutes: number } {
  const total = Math.max(0, Math.round(minutes));
  return { days: Math.floor(total / 1440), hours: Math.floor((total % 1440) / 60), minutes: total % 60 };
}

/** Месяцы над картой: подпись ставится над первой неделей и над каждой неделей, где месяц сменился. Месяц недели — по четвергу (середина недели с понедельника). */
export function monthColumns(days: readonly { date: string }[]): { column: number; month: string }[] {
  const out: { column: number; month: string }[] = [];
  for (let column = 0; column * 7 < days.length; column++) {
    const probe = days[Math.min(column * 7 + 3, days.length - 1)]!;
    const month = probe.date.slice(0, 7);
    if (out.at(-1)?.month !== month) out.push({ column, month });
  }
  return out;
}
