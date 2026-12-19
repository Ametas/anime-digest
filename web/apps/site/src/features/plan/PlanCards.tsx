import { useTranslation } from '@anime-hub/i18n';
import { Panel, Skeleton, SkeletonGroup, SkeletonText } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { FeatureValueText } from './FeatureValueText';
import { usePlans } from './hooks';
import { featureLabel, planPrice } from './label';
import { type PlanInfo, sortFeatures, valueOf } from './model';
import styles from './Plan.module.css';

export interface PlanCardsProps {
  /** Без входа: тарифы из публичной ручки (гостевая главная). */
  guest?: boolean;
  /** Кнопка под карточкой (прижата к низу, чтобы кнопки стояли в ряд при разной длине списка). */
  action: (plan: PlanInfo) => ReactNode;
  /** Пометка рядом с названием. */
  badge?: (plan: PlanInfo) => ReactNode;
}

/** Тарифы карточками рядом: название, цена и значения фич из API. Решение «можно ли» здесь не принимается — только показ. */
export function PlanCards({ guest = false, action, badge }: PlanCardsProps) {
  const { t } = useTranslation('site');
  const plans = usePlans(guest);
  if (plans.isPending) {
    return (
      <SkeletonGroup aria-label={t('plan.loading')}>
        <ul className={styles.cards}>
          {[0, 1].map((i) => (
            <li key={i} className={styles.cardItem}>
              <Panel className={styles.card}>
                <Skeleton width="5rem" height="16px" />
                <Skeleton width="11rem" height="28px" />
                <SkeletonText lines={3} />
                <Skeleton width="100%" height="44px" className={styles.skAction} />
              </Panel>
            </li>
          ))}
        </ul>
      </SkeletonGroup>
    );
  }
  if (plans.isError) return <p role="alert">{t('plan.error')}</p>;
  const sorted = [...plans.data].sort((a, b) => a.rank - b.rank);
  return (
    <ul className={styles.cards}>
      {sorted.map((p) => (
        <li key={p.code} className={styles.cardItem}>
          <Panel className={styles.card} tone={p.price_stars > 0 ? 'deep' : 'plain'} title={p.name} aside={badge?.(p)}>
            <p className={styles.cardPrice}>{planPrice(t, p)}</p>
            <ul className={styles.cardFeatures}>
              {sortFeatures(p.features).map((f) => (
                <li key={f.key} data-off={!f.enabled || undefined}>
                  <span>{featureLabel(t, f)}</span>
                  <FeatureValueText value={valueOf(f)} />
                </li>
              ))}
            </ul>
            <div className={styles.cardAction}>{action(p)}</div>
          </Panel>
        </li>
      ))}
    </ul>
  );
}
