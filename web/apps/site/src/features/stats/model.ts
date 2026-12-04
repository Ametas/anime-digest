/** Минуты → «Д д Ч ч»: примерное время просмотра крупными единицами (сутки, часы); меньше часа — минуты. */
export function splitMinutes(minutes: number): { days: number; hours: number; minutes: number } {
  const total = Math.max(0, Math.round(minutes));
  return { days: Math.floor(total / 1440), hours: Math.floor((total % 1440) / 60), minutes: total % 60 };
}
