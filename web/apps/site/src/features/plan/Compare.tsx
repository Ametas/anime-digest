import { useTranslation } from '@anime-hub/i18n';
import { CompareTable, Panel, SkeletonRows } from '@anime-hub/ui';
import { FeatureValueText } from './FeatureValueText';
import { useEntitlements, usePlans } from './hooks';
import { featureLabel } from './label';
import { type PlanFeature, sortFeatures, valueOf } from './model';

/** Сравнение тарифов таблицей: значения фич и цена из `/v1/plans`; свой тариф выделен. Оплаты здесь нет — она остаётся в боте. */
export function Compare() {
  const { t } = useTranslation('site');
  const plans = usePlans();
  const mine = useEntitlements().data?.plan.code;
  if (plans.isPending) return <SkeletonRows rows={5} aria-label={t('plan.loading')} />;
  if (plans.isError) return <p role="alert">{t('plan.error')}</p>;
  const sorted = [...plans.data].sort((a, b) => a.rank - b.rank);
  const byKey = new Map<string, PlanFeature>();
  for (const p of sorted) for (const f of p.features) if (!byKey.has(f.key)) byKey.set(f.key, f);
  const price = (p: (typeof sorted)[number]) => (p.price_stars === 0 ? t('plan.free') : `${t('plan.price', { count: p.price_stars })}${p.period_days ? ` · ${t('plan.days', { count: p.period_days })}` : ` · ${t('plan.forever')}`}`);
  return (
    <Panel title={sorted.map((p) => p.name).join(' / ')} aside={t('plan.compareHint')}>
      <CompareTable
        aria-label={t('plan.compare')}
        corner={t('plan.feature.label')}
        columns={sorted.map((p) => ({ key: p.code, label: p.name, highlight: p.code === mine }))}
        rows={[
          { key: '_price', label: t('plan.priceRow'), cells: sorted.map(price) },
          ...sortFeatures([...byKey.values()]).map((f) => ({
            key: f.key,
            label: featureLabel(t, f),
            cells: sorted.map((p) => {
              const pf = p.features.find((x) => x.key === f.key);
              return pf ? <FeatureValueText value={valueOf(pf)} /> : '—';
            }),
          })),
        ]}
      />
    </Panel>
  );
}
