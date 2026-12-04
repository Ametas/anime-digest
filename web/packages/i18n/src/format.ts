import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';

/** Форматы дат и чисел через `Intl`: единственное место, где они создаются (docs/web-design.md, §5а). */
export function useFormat() {
  const { i18n } = useTranslation();
  const lng = i18n.language;
  return useMemo(() => ({
    number: (n: number) => new Intl.NumberFormat(lng).format(n),
    date: (d: Date | string | number) => new Intl.DateTimeFormat(lng, { day: 'numeric', month: 'short', year: 'numeric' }).format(new Date(d)),
    dateTime: (d: Date | string | number) => new Intl.DateTimeFormat(lng, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }).format(new Date(d)),
    /** Время суток `ЧЧ:ММ`; `timeZone` — пояс пользователя из профиля (без него — пояс браузера). */
    time: (d: Date | string | number, timeZone?: string) => new Intl.DateTimeFormat(lng, { hour: '2-digit', minute: '2-digit', timeZone }).format(new Date(d)),
    /** День недели коротко («пн»); дата `YYYY-MM-DD` читается как календарный день, без сдвига пояса. */
    weekday: (isoDay: string) => new Intl.DateTimeFormat(lng, { weekday: 'short', timeZone: 'UTC' }).format(new Date(`${isoDay}T00:00:00Z`)),
    /** «4 дек.» из календарного дня `YYYY-MM-DD`. */
    dayMonth: (isoDay: string) => new Intl.DateTimeFormat(lng, { day: 'numeric', month: 'short', timeZone: 'UTC' }).format(new Date(`${isoDay}T00:00:00Z`)),
    /** «дек. 26» — месяц и год для подписей столбиков из `YYYY-MM[-DD]`. */
    monthYear: (month: string) => new Intl.DateTimeFormat(lng, { month: 'short', year: '2-digit', timeZone: 'UTC' }).format(new Date(`${month.slice(0, 7)}-01T00:00:00Z`)),
    /** «пятница, 4 декабря». */
    weekdayDate: (d: Date | string | number) => new Intl.DateTimeFormat(lng, { weekday: 'long', day: 'numeric', month: 'long' }).format(new Date(d)),
    /** «4 декабря 2026 г.» */
    dateLong: (d: Date | string | number) => new Intl.DateTimeFormat(lng, { dateStyle: 'long' }).format(new Date(d)),
    relative: (value: number, unit: Intl.RelativeTimeFormatUnit) => new Intl.RelativeTimeFormat(lng, { numeric: 'auto' }).format(value, unit),
  }), [lng]);
}
