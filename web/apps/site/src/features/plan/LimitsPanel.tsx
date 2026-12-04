import { useTranslation } from '@anime-hub/i18n';
import { Badge, Panel, Progress } from '@anime-hub/ui';
import { FeatureValueText } from './FeatureValueText';
import { useEntitlements } from './hooks';
import { featureLabel } from './label';
import { sortFeatures, valueOf } from './model';
import styles from './Plan.module.css';

/** «Мои лимиты»: счётчики с полосой и остатком, ниже «Возможности» (включено или «только в Pro»). Всё из `/v1/me/entitlements`: решает API, не клиент. */
export function LimitsPanel() {
  const { t } = useTranslation('site');
  const ent = useEntitlements();
  if (!ent.data) return null;
  const { plan, features } = ent.data;
  const limits = sortFeatures(features.filter((f) => f.kind === 'limit' && f.enabled));
  const flags = sortFeatures(features.filter((f) => f.kind !== 'limit' || !f.enabled));
  return (
    <Panel title={t('plan.limits')} aside={t('plan.ofPlan', { name: plan.name })}>
      <ul className={styles.limits}>
        {limits.map((f) => {
          const v = valueOf(f);
          const share = v.kind === 'limit' && v.used !== null && v.limit > 0 ? (v.used / v.limit) * 100 : 0;
          return (
            <li key={f.key}>
              <span>{featureLabel(t, f)}</span>
              {v.kind === 'limit' ? <Progress value={share} aria-label={featureLabel(t, f)} /> : <span aria-hidden="true" />}
              <span className={styles.amount}><FeatureValueText value={v} /></span>
            </li>
          );
        })}
      </ul>
      {flags.length > 0 && (
        <>
          <h4 className={styles.sub}>{t('plan.flags')}</h4>
          <ul className={styles.flags}>
            {flags.map((f) => (
              <li key={f.key}>
                <span>{featureLabel(t, f)}</span>
                {f.enabled ? <FeatureValueText value={valueOf(f)} /> : <Badge tone="off">{t('plan.proOnly')}</Badge>}
              </li>
            ))}
          </ul>
        </>
      )}
    </Panel>
  );
}
