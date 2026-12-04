import { useTranslation } from '@anime-hub/i18n';
import { Badge } from '@anime-hub/ui';
import type { FeatureValue } from './model';

/** Значение фичи текстом: «Включено», «Нет», «без лимита», «12 из 50 в месяц». Одно место для моего тарифа и сравнения. */
export function FeatureValueText({ value }: { value: FeatureValue }) {
  const { t } = useTranslation('site');
  switch (value.kind) {
    case 'off': return <Badge tone="off">{t('plan.value.off')}</Badge>;
    case 'on': return <Badge tone="ok">{t('plan.value.on')}</Badge>;
    case 'unlimited': return <Badge tone="ok">{t('plan.value.unlimited')}</Badge>;
    case 'limit': {
      const period = t(`plan.period.${value.period}`, { defaultValue: '' });
      const base = value.used === null ? t('plan.value.upTo', { limit: value.limit }) : t('plan.value.usedOf', { used: value.used, limit: value.limit });
      return <span>{period ? `${base} ${period}` : base}</span>;
    }
  }
}
