import { useTranslation } from '@anime-hub/i18n';
import { MyPlan } from './MyPlan';
import { Plans } from './Plans';
import styles from './Plan.module.css';

/** Страница тарифа: мой тариф и сравнение. Платёжных кнопок нет: счета отложены, Stars остаются в боте. */
export function TariffScreen() {
  const { t } = useTranslation('site');
  return (
    <div className={styles.screen}>
      <MyPlan />
      <h2>{t('plan.compare')}</h2>
      <Plans />
      <p className={styles.until}>{t('plan.payInBot')}</p>
    </div>
  );
}
