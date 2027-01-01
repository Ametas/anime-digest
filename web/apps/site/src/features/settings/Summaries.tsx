import { pickLanguage, useTranslation } from '@anime-hub/i18n';
import { useDiarySettings } from '../diary';
import { useProfile } from '../session';
import { usePlanUse } from './usePlanUse';

/** Коротко для списка разделов: как показан дневник. */
export function DiarySummary() {
  const { t } = useTranslation('site');
  const settings = useDiarySettings().data;
  return settings ? t(settings.group_franchises ? 'settings.summary.grouped' : 'settings.summary.separate') : null;
}

/** Коротко для списка разделов: язык сайта и часовой пояс. */
export function LocaleSummary() {
  const { t } = useTranslation('site');
  const profile = useProfile().data;
  return profile ? `${t(`settings.language.${pickLanguage(profile.language)}`)}, ${profile.timezone}` : null;
}

/** Тариф и занятые записи одной строкой: под именем человека. */
export function PlanSummary() {
  const { t } = useTranslation('site');
  const { name, used, limit } = usePlanUse();
  if (!name) return null;
  return used == null || limit == null ? name : t('settings.summary.plan', { name, used, limit });
}
