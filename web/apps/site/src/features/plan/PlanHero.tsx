import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Panel, Skeleton, SkeletonGroup } from '@anime-hub/ui';
import { useEntitlements } from './hooks';
import styles from './Plan.module.css';

/** Шапка страницы: «ВАШ ТАРИФ» и огромное название тарифа, срок подписки; оплата — в боте. Название и срок — из `/v1/me/entitlements`. */
export function PlanHero() {
  const { t } = useTranslation('site');
  const { dateLong } = useFormat();
  const ent = useEntitlements();
  if (ent.isPending) {
    // та же панель и та же раскладка: метка, огромное название тарифа, срок
    return (
      <SkeletonGroup aria-label={t('plan.loading')}>
        <Panel tone="deep">
          <div className={styles.hero}>
            <div className={styles.skStack}>
              <Skeleton width="7rem" height="10px" />
              <Skeleton width="min(22rem, 60vw)" height="clamp(3rem, 1.5rem + 6vw, 6.5rem)" />
              <Skeleton width="16rem" height="12px" />
            </div>
          </div>
        </Panel>
      </SkeletonGroup>
    );
  }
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
