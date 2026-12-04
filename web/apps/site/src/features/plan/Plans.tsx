import { useTranslation } from '@anime-hub/i18n';
import { Badge, Panel } from '@anime-hub/ui';
import { FeatureValueText } from './FeatureValueText';
import { useEntitlements, usePlans } from './hooks';
import { featureLabel } from './label';
import { sortFeatures, valueOf } from './model';
import styles from './Plan.module.css';

/** Сравнение тарифов: цена в Stars, срок и значения фич из `/v1/plans`. Оплаты здесь нет — она остаётся в боте. */
export function Plans() {
  const { t } = useTranslation('site');
  const plans = usePlans();
  const mine = useEntitlements().data?.plan.code;
  if (plans.isPending) return <p role="status">{t('plan.loading')}</p>;
  if (plans.isError) return <p role="alert">{t('plan.error')}</p>;
  const sorted = [...plans.data].sort((a, b) => a.rank - b.rank);
  return (
    <div className={styles.plans}>
      {sorted.map((p) => (
        <Panel key={p.code} title={p.name} aside={p.code === mine ? <Badge tone="ok">{t('plan.current')}</Badge> : undefined}>
          <p className={styles.price}>
            {p.price_stars === 0 ? t('plan.free') : t('plan.price', { count: p.price_stars })}
            {p.period_days ? <span> · {t('plan.days', { count: p.period_days })}</span> : p.price_stars > 0 ? <span> · {t('plan.forever')}</span> : null}
          </p>
          <dl className={styles.list}>
            {sortFeatures(p.features).map((f) => (
              <div key={f.key} className={styles.item}>
                <dt>{featureLabel(t, f)}</dt>
                <dd><FeatureValueText value={valueOf(f)} /></dd>
              </div>
            ))}
          </dl>
        </Panel>
      ))}
    </div>
  );
}
