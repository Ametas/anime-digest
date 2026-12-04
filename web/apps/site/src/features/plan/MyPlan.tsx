import { useTranslation } from '@anime-hub/i18n';
import { Badge, Panel } from '@anime-hub/ui';
import { FeatureValueText } from './FeatureValueText';
import { useEntitlements } from './hooks';
import { sortFeatures, valueOf } from './model';
import { featureLabel } from './label';
import styles from './Plan.module.css';

/** Мой тариф: название, срок и все фичи с остатками из `/v1/me/entitlements`. */
export function MyPlan() {
  const { t, i18n } = useTranslation('site');
  const ent = useEntitlements();
  if (ent.isPending) return <p role="status">{t('plan.loading')}</p>;
  if (ent.isError) return <p role="alert">{t('plan.error')}</p>;
  const { plan, features } = ent.data;
  const ends = plan.ends_at ? new Intl.DateTimeFormat(i18n.language, { dateStyle: 'long' }).format(new Date(plan.ends_at)) : null;
  return (
    <Panel title={t('plan.mine')} aside={<Badge tone={plan.code === 'free' ? 'neutral' : 'pro'}>{plan.name}</Badge>}>
      {ends && <p className={styles.until}>{plan.auto_renew ? t('plan.renews', { date: ends }) : t('plan.until', { date: ends })}</p>}
      <dl className={styles.list}>
        {sortFeatures(features).map((f) => (
          <div key={f.key} className={styles.item}>
            <dt>{featureLabel(t, f)}</dt>
            <dd><FeatureValueText value={valueOf(f)} /></dd>
          </div>
        ))}
      </dl>
    </Panel>
  );
}
