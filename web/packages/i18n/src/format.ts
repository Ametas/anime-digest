import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';

/** Форматы дат и чисел через `Intl`: единственное место, где они создаются (docs/web-design.md, §5а). */
export function useFormat() {
  const { i18n } = useTranslation();
  const lng = i18n.language;
  return useMemo(() => ({
    number: (n: number) => new Intl.NumberFormat(lng).format(n),
    /** Большое число коротко: «6,1 млн». */
    compact: (n: number) => new Intl.NumberFormat(lng, { notation: 'compact', maximumFractionDigits: 1 }).format(n),
    /** «04.12» из календарного дня: подписи узких столбиков. */
    dayNumeric: (isoDay: string) => new Intl.DateTimeFormat(lng, { day: '2-digit', month: '2-digit', timeZone: 'UTC' }).format(new Date(`${isoDay}T00:00:00Z`)),
    date: (d: Date | string | number) => new Intl.DateTimeFormat(lng, { day: 'numeric', month: 'short', year: 'numeric' }).format(new Date(d)),
    yearInZone: (d: Date | string, timeZone: string) => Number(new Intl.DateTimeFormat("en", { year: "numeric", timeZone }).format(new Date(d))),
    dateTime: (d: Date | string | number) => new Intl.DateTimeFormat(lng, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }).format(new Date(d)),
    /** Время суток `ЧЧ:ММ`; `timeZone` — пояс пользователя из профиля (без него — пояс браузера). */
    time: (d: Date | string | number, timeZone?: string) => new Intl.DateTimeFormat(lng, { hour: '2-digit', minute: '2-digit', timeZone }).format(new Date(d)),
    /** День недели коротко («пн»); дата `YYYY-MM-DD` читается как календарный день, без сдвига пояса. */
    weekday: (isoDay: string) => new Intl.DateTimeFormat(lng, { weekday: 'short', timeZone: 'UTC' }).format(new Date(`${isoDay}T00:00:00Z`)),
    /** «Среда» с заглавной: заголовок дня недели из даты `YYYY-MM-DD`. */
    weekdayName: (isoDay: string) => {
      const name = new Intl.DateTimeFormat(lng, { weekday: 'long', timeZone: 'UTC' }).format(new Date(`${isoDay}T00:00:00Z`));
      return name.charAt(0).toLocaleUpperCase(lng) + name.slice(1);
    },
    /** «4 дек.» из календарного дня `YYYY-MM-DD`. */
    dayMonth: (isoDay: string) => new Intl.DateTimeFormat(lng, { day: 'numeric', month: 'short', timeZone: 'UTC' }).format(new Date(`${isoDay}T00:00:00Z`)),
    /** «дек. 26» — месяц и год для подписей столбиков из `YYYY-MM[-DD]`. */
    monthYear: (month: string) => new Intl.DateTimeFormat(lng, { month: 'short', year: '2-digit', timeZone: 'UTC' }).format(new Date(`${month.slice(0, 7)}-01T00:00:00Z`)),
    /** «пятница, 4 декабря». */
    weekdayDate: (d: Date | string | number) => new Intl.DateTimeFormat(lng, { weekday: 'long', day: 'numeric', month: 'long' }).format(new Date(d)),
    /** «4 декабря 2026 г.» */
    dateLong: (d: Date | string | number) => new Intl.DateTimeFormat(lng, { dateStyle: 'long' }).format(new Date(d)),
    /** Размер в байтах, как его читает человек: «12,4 МБ». */
    bytes: (n: number) => {
      const units = ['byte', 'kilobyte', 'megabyte', 'gigabyte', 'terabyte'] as const;
      let value = n;
      let i = 0;
      while (value >= 1024 && i < units.length - 1) { value /= 1024; i++; }
      return new Intl.NumberFormat(lng, { style: 'unit', unit: units[i], unitDisplay: 'short', maximumFractionDigits: i === 0 ? 0 : 1 }).format(value);
    },
    /** Промежуток в секундах двумя старшими единицами: «3 д 4 ч», «12 мин 5 с». */
    span: (secs: number) => {
      const parts = [['day', 86400], ['hour', 3600], ['minute', 60], ['second', 1]] as const;
      let rest = Math.max(0, Math.floor(secs));
      const out: string[] = [];
      for (const [unit, size] of parts) {
        const n = Math.floor(rest / size);
        rest -= n * size;
        if (n > 0 || (out.length === 0 && unit === 'second')) out.push(new Intl.NumberFormat(lng, { style: 'unit', unit, unitDisplay: 'narrow' }).format(n));
        if (out.length === 2) break;
      }
      return out.join(' ');
    },
    relative: (value: number, unit: Intl.RelativeTimeFormatUnit) => new Intl.RelativeTimeFormat(lng, { numeric: 'auto' }).format(value, unit),
  }), [lng]);
}
