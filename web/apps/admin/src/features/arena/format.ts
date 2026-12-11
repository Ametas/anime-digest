import { useTranslation } from '@anime-hub/i18n';

/**
 * Форматы арены в одном месте: доллары с точностью до долей цента (ход стоит копейки, округление до цента скрыло бы разницу между моделями),
 * секунды и доли. Неизвестное значение — прочерк, а не ноль.
 */
export function useArenaFormat() {
  const { t, i18n } = useTranslation('admin');
  const money = new Intl.NumberFormat(i18n.language, { style: 'currency', currency: 'USD', minimumFractionDigits: 4, maximumFractionDigits: 4 });
  const sec = new Intl.NumberFormat(i18n.language, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const pct = new Intl.NumberFormat(i18n.language, { style: 'percent', maximumFractionDigits: 0 });
  return {
    money: (v: number | null | undefined) => (v == null ? '—' : money.format(v)),
    seconds: (ms: number | null | undefined) => (ms == null ? '—' : t('arena.latency', { seconds: sec.format(ms / 1000) })),
    percent: (v: number | null | undefined) => (v == null ? '—' : pct.format(v)),
  };
}
