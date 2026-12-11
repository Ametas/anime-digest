import { useTranslation } from '@anime-hub/i18n';
import { useMoney, usePercent } from '../../shared/format';

/** Форматы арены: деньги и доли (общие для админки) и секунды. */
export function useArenaFormat() {
  const { t, i18n } = useTranslation('admin');
  const money = useMoney();
  const sec = new Intl.NumberFormat(i18n.language, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  return {
    money,
    seconds: (ms: number | null | undefined) => (ms == null ? '—' : t('arena.latency', { seconds: sec.format(ms / 1000) })),
    percent: usePercent(),
  };
}
