import { useTranslation } from '@anime-hub/i18n';
import { Button, Progress, SettingGroup, SettingRow } from '@anime-hub/ui';
import { Link } from 'react-router';
import styles from './PlanPanel.module.css';
import { usePlanUse } from './usePlanUse';

/** Тариф: название, сколько записей занято из лимита и переход на страницу тарифа. Цены и лимиты — только из API. */
export function PlanPanel() {
  const { t } = useTranslation('site');
  const { name, used, limit } = usePlanUse();
  const label = t('settings.plan.entries');
  const hint = used == null ? undefined : limit == null ? t('settings.plan.unlimited') : (
    <>{t('settings.plan.used', { used, limit })}<Progress className={styles.bar} value={(used / Math.max(1, limit)) * 100} tone={used >= limit ? 'bad' : 'normal'} aria-label={label} /></>
  );
  return (
    <SettingGroup title={t('settings.plan.title')}>
      <SettingRow title={name ?? t('settings.plan.title')} hint={hint}>
        <Button asChild size="sm"><Link to="/pro">{t('settings.plan.link')}</Link></Button>
      </SettingRow>
    </SettingGroup>
  );
}
