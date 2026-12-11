import { useTranslation } from '@anime-hub/i18n';

/** Доллары с точностью до долей цента: запрос к модели стоит копейки, округление до цента скрыло бы разницу. Неизвестное значение — прочерк, не ноль. */
export function useMoney() {
  const { i18n } = useTranslation();
  const fmt = new Intl.NumberFormat(i18n.language, { style: 'currency', currency: 'USD', minimumFractionDigits: 4, maximumFractionDigits: 4 });
  return (v: number | null | undefined) => (v == null ? '—' : fmt.format(v));
}

/** Доли в процентах без дробной части; неизвестное — прочерк. */
export function usePercent() {
  const { i18n } = useTranslation();
  const fmt = new Intl.NumberFormat(i18n.language, { style: 'percent', maximumFractionDigits: 0 });
  return (v: number | null | undefined) => (v == null ? '—' : fmt.format(v));
}
