import type { components } from '@anime-hub/api/admin';
import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Field, FormGrid, Medallion, Panel, Select, SkeletonRows, toast } from '@anime-hub/ui';
import { useState } from 'react';
import { useAchievements } from './useAchievements';
import styles from './AwardPanel.module.css';

type Item = components['schemas']['Achievement'];
type Action = components['schemas']['AchievementAction'];

function AwardRow({ item, submit, pending }: { item: Item; submit: (action: Action, reason: string, done: () => void) => void; pending: boolean }) {
  const { t } = useTranslation('admin');
  const { number } = useFormat();
  const [action, setAction] = useState<Action>();
  const [reason, setReason] = useState('');
  const title = item.reveal?.title ?? t(`common:awards.name.${item.code}`);
  const decision = item.unlocked ? 'revoke' : 'grant';
  const label = (value: Action) => t('awardAdmin.action', { action: t(`awardAdmin.${value}`), name: title });
  const clear = () => { setReason(''); setAction(undefined); };
  return (
    <li className={styles.row}>
      <div className={styles.icon}><Medallion tone={item.rarity} label={t(`common:awards.rarity.${item.rarity}`)} artwork={item.artwork} dim={!item.unlocked} /></div>
      <div className={styles.details}>
        <strong>{title}</strong>
        <span>{item.reveal?.condition ?? t(`common:awards.metric.${item.metric}`)} · {t('common:awards.progress', { value: number(item.progress), goal: number(item.goal) })}</span>
        <div className={styles.actions}>
          <Badge tone={item.unlocked ? 'ok' : 'off'}>{t(item.unlocked ? 'common:awards.earned' : 'awardAdmin.locked')}</Badge>
          {t(item.granted == null ? 'awardAdmin.auto' : item.granted ? 'awardAdmin.granted' : 'awardAdmin.revoked')}
        </div>
        {!action && <div className={styles.actions}>
          <Button size="sm" disabled={pending} aria-label={label(decision)} onClick={() => setAction(decision)}>{t(`awardAdmin.${decision}`)}</Button>
          {item.granted != null && <Button variant="link" disabled={pending} aria-label={label('reset')} onClick={() => setAction('reset')}>{t('awardAdmin.reset')}</Button>}
        </div>}
      </div>
      {action && <div className={styles.editor}>
        <strong>{label(action)}</strong>
        <FormGrid aria-label={label(action)} onSubmit={(e) => {
          e.preventDefault();
          if (reason.trim() && !pending) submit(action, reason.trim(), clear);
        }} actions={
          <>
            <Button type="submit" variant={action === 'revoke' ? 'danger' : 'fill'} loading={pending} disabled={!reason.trim()}>{t('awardAdmin.confirm')}</Button>
            <Button disabled={pending} onClick={clear}>{t('awardAdmin.cancel')}</Button>
          </>
        }>
          <Field label={t('awardAdmin.reason')} required maxLength={200} disabled={pending} value={reason} onChange={(e) => setReason(e.target.value)} />
        </FormGrid>
      </div>}
    </li>
  );
}

function AwardList({ telegramId, timezone, created }: { telegramId: number; timezone: string; created: string }) {
  const { t } = useTranslation('admin');
  const { yearInZone } = useFormat();
  const [period, setPeriod] = useState('all');
  const { awards, change } = useAchievements(telegramId, period === 'all' ? undefined : Number(period));
  const now = yearInZone(new Date(), timezone);
  const years = Array.from({ length: Math.max(1, now - yearInZone(created, timezone) + 1) }, (_, i) => String(now - i));
  const items = awards.data?.items ?? [];
  const earned = items.filter((a) => a.unlocked);
  return (
    <>
      <Select label={t('awardAdmin.period')} value={period} disabled={change.isPending} onValueChange={setPeriod}
        options={[{ value: 'all', label: t('common:awards.lifetime') }, ...years.map((value) => ({ value, label: value }))]} />
      {awards.isPending ? <SkeletonRows rows={3} aria-label={t('common:awards.loading')} /> : awards.isError ? (
        <Button onClick={() => void awards.refetch()}>{t('common:awards.error')} · {t('common:retry')}</Button>
      ) : (
        <>
          <strong>{t('common:awards.count', { earned: earned.length, total: items.length })}</strong>
          <ul className={styles.list}>
            {[...earned, ...items.filter((a) => !a.unlocked)].map((item) => (
              <AwardRow key={`${period}-${item.code}`} item={item} pending={change.isPending} submit={(action, reason, done) => {
                change.mutate({ code: item.code, body: { action, reason } }, {
                  onSuccess: () => { done(); toast.success(t('awardAdmin.done')); },
                  onError: () => toast.error(t('awardAdmin.error')),
                });
              }} />
            ))}
          </ul>
        </>
      )}
    </>
  );
}

export function AwardPanel(props: Parameters<typeof AwardList>[0]) {
  const { t } = useTranslation('admin');
  const [open, setOpen] = useState(false);
  return (
    <Panel title={t('common:awards.title')} flow>
      <Button size="sm" aria-expanded={open} onClick={() => setOpen(!open)}>{t(open ? 'awardAdmin.close' : 'awardAdmin.open')}</Button>
      {open && <AwardList {...props} />}
    </Panel>
  );
}
