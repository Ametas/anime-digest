import type { useTranslation } from '@anime-hub/i18n';

type T = ReturnType<typeof useTranslation<'site'>>['t'];

/** «За 15 минут» или «В момент выхода». */
export const leadLabel = (t: T, minutes: number) => (minutes === 0 ? t('settings.notify.lead.now') : t('settings.notify.lead.value', { count: minutes }));
