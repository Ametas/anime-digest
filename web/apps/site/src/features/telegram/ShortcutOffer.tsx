import { useTranslation } from '@anime-hub/i18n';
import { toast } from '@anime-hub/ui';
import { useEffect } from 'react';
import { launches } from './launch';
import { useHomeShortcut } from './useHomeShortcut';

/** На каком открытии предлагаем ярлык: человек уже возвращается сам, а не заглянул один раз. */
const ON_LAUNCH = 3;
const SHOW_MS = 12_000;

/** Одно предложение поставить ярлык на главный экран; дальше оно живёт в настройках. */
export function ShortcutOffer() {
  const { t } = useTranslation('site');
  const { offered, add } = useHomeShortcut();
  useEffect(() => {
    if (!offered || launches() !== ON_LAUNCH) return;
    toast(t('telegram.shortcut.offer'), { id: 'shortcut', duration: SHOW_MS, action: { label: t('telegram.shortcut.add'), onClick: add } });
  }, [offered, add, t]);
  return null;
}
