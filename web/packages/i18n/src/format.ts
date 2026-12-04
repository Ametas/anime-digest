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
    relative: (value: number, unit: Intl.RelativeTimeFormatUnit) => new Intl.RelativeTimeFormat(lng, { numeric: 'auto' }).format(value, unit),
  }), [lng]);
}
