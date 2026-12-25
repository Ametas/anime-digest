import { useTranslation } from '@anime-hub/i18n';
import { Button, Progress, useRise } from '@anime-hub/ui';
import { Link } from 'react-router';
import { type Media, wordsFor } from '../media';
import { useEntitlements } from '../plan';
import { useSummary } from './hooks';
import styles from './QuotaStrip.module.css';

/** Полоса лимита записей тарифа над «Продолжить»: тариф, «N из L», шкала и переход на страницу тарифа. Лимит и счёт — из API; у безлимитного тарифа полосы нет. */
export function QuotaStrip({ media = 'anime' }: { media?: Media }) {
  const { t } = useTranslation('site');
  const rise = useRise();
  const summary = useSummary(media);
  const plan = useEntitlements();
  const limit = summary.data?.limit;
  if (limit == null || !summary.data) return null;
  const used = summary.data.used;
  const percent = Math.min(100, Math.round((used / limit) * 100));
  const full = used >= limit;
  const tone = full ? 'bad' : percent >= 90 ? 'warn' : 'normal';
  return (
    <div {...rise} className={`${styles.quota} ${full ? styles.full : percent >= 90 ? styles.warn : ''}`}>
      <p className={styles.text}>
        <b>{plan.data?.plan.name ?? t('diary.quota.plan')}</b> · {t('diary.quota.entries', { context: wordsFor(media) })} <b>{t('diary.quota.of', { used, limit })}</b>
        {full && ` — ${t('diary.quota.full', { context: wordsFor(media) })}`}
      </p>
      <Progress className={styles.bar} value={percent} tone={tone} aria-label={t('diary.quota.label')} />
      <Button asChild size="sm"><Link to="/pro">{t('diary.quota.upgrade')}</Link></Button>
    </div>
  );
}
