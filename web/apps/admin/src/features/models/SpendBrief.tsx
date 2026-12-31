import { useTranslation } from '@anime-hub/i18n';
import { Panel, Progress, SkeletonTiles, Stat } from '@anime-hub/ui';
import { Link } from 'react-router';
import { useMoney } from '../../shared/format';
import { useUsage } from './hooks';
import styles from './Models.module.css';

/** Расход за месяц коротко: сумма и на что она ушла. Подробности — на экране подключений. */
export function SpendBrief() {
  const { t } = useTranslation('admin');
  const money = useMoney(2);
  const q = useUsage(30);
  if (q.isPending) return <SkeletonTiles count={1} aria-label={t('common.loading')} />;
  if (q.isError) return <p role="alert">{t('llm.usage.failed')}</p>;
  const { total, purposes } = q.data;
  const top = [...purposes].sort((a, b) => b.spend.cost - a.spend.cost).slice(0, 5);
  return (
    <Panel title={t('llm.usage.title')} aside={<Link to="/models/connections">{t('llm.usage.more')}</Link>} flow>
      <Stat compact label={t('llm.usage.days', { count: 30 })} value={money(total.unpriced > 0 && total.cost === 0 ? null : total.cost)} hint={t('llm.usage.requestsN', { count: total.requests })} />
      {total.cost > 0 && (
        <ul className={styles.top}>
          {top.map((p) => {
            const name = t(`llm.usage.purposes.${p.purpose}`);
            return <li key={p.purpose}><span>{name}</span><b>{money(p.spend.cost)}</b><Progress className={styles.bar} value={(p.spend.cost / total.cost) * 100} aria-label={name} /></li>;
          })}
        </ul>
      )}
    </Panel>
  );
}
