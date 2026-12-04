import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, SettingRow } from '@anime-hub/ui';
import { Link } from 'react-router';
import { useSummary } from '../diary';
import { useEntitlements } from '../plan';

/** Строка «Тариф»: название тарифа, сколько записей занято из лимита и переход на страницу тарифа. Цены и лимиты — только из API. */
export function PlanRow() {
  const { t } = useTranslation('site');
  const plan = useEntitlements();
  const summary = useSummary();
  const limit = summary.data?.limit;
  const hint = [limit != null && summary.data ? t('settings.plan.used', { used: summary.data.used, limit }) : null, t('settings.plan.hint')].filter(Boolean).join(' ');
  return (
    <SettingRow title={t('settings.plan.title')} badge={plan.data && <Badge tone={plan.data.plan.code === 'free' ? 'off' : 'pro'}>{plan.data.plan.name}</Badge>} hint={hint}>
      <Button asChild variant="fill" size="sm"><Link to="/pro">{t('settings.plan.link')}</Link></Button>
    </SettingRow>
  );
}
