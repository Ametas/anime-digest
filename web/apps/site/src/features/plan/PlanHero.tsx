import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Panel, SkeletonRows } from '@anime-hub/ui';
import { useEntitlements } from './hooks';
import styles from './Plan.module.css';

/** Шапка страницы: «ВАШ ТАРИФ» и огромное название тарифа, срок подписки; оплата — в боте. Название и срок — из `/v1/me/entitlements`. */
export function PlanHero() {
  const { t } = useTranslation('site');
  const { dateLong } = useFormat();
  const ent = useEntitlements();
  if (ent.isPending) return <SkeletonRows rows={5} aria-label={t('plan.loading')} />;
  if (ent.isError) return <p role="alert">{t('plan.error')}</p>;
  const { plan } = ent.data;
  const ends = plan.ends_at ? dateLong(plan.ends_at) : null;
  return (
    <Panel tone="deep" aria-label={t('plan.mine')}>
      <div className={styles.hero}>
        <div>
          <span className={styles.tag}>{t('plan.yourPlan')}</span>
          <strong className={styles.name}>{plan.name}</strong>
          <p className={styles.until}>{ends ? t(plan.auto_renew ? 'plan.renews' : 'plan.until', { date: ends }) : t('plan.noEnd')}</p>
        </div>
        <p className={styles.payInBot}>{t('plan.payInBot')}</p>
      </div>
    </Panel>
  );
}
