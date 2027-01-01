import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';

/** Сколько подписок занято: «2 из 3», без лимита — просто число. */
export function useSubsCount(subs: Pick<components['schemas']['Subscriptions'], 'used' | 'limit'> | undefined): string | undefined {
  const { t } = useTranslation('site');
  if (!subs) return undefined;
  return subs.limit == null ? String(subs.used) : t('settings.notify.subs.of', { used: subs.used, limit: subs.limit });
}
