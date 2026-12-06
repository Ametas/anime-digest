import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, Select, SettingRow, Switch } from '@anime-hub/ui';
import { type FormEvent, useState } from 'react';
import { useProfile } from '../session';
import { BotBanner } from './BotBanner';
import { useNotifySettings, usePutLead, usePutSettings } from './hooks';
import styles from './Notifications.module.css';

/** Варианты «за сколько минут до выхода»: ряд из бота; 0 — в момент выхода. Предел и доступность решает API. */
const LEADS = [0, 5, 10, 15, 30, 45, 60, 90, 120, 180] as const;

/** Время дайджеста и тихие часы: сохраняются кнопкой, пустые тихие часы выключают их (обе границы или ни одной — так требует API). */
function TimesRow({ digest, from, to, enabled }: { digest: string; from: string | null | undefined; to: string | null | undefined; enabled: boolean }) {
  const { t } = useTranslation('site');
  const save = usePutSettings();
  const [d, setD] = useState(digest);
  const [f, setF] = useState(from ?? '');
  const [q, setQ] = useState(to ?? '');
  const half = Boolean(f) !== Boolean(q);
  const dirty = d !== digest || f !== (from ?? '') || q !== (to ?? '');
  const submit = (e: FormEvent) => {
    e.preventDefault();
    save.mutate({ digest_time: d, notifications_enabled: enabled, quiet_from: f || null, quiet_to: q || null });
  };
  const bad = save.error instanceof ApiError && save.error.status === 400;
  return (
    <SettingRow title={t('settings.notify.times')} hint={t('settings.notify.timesHint')}>
      <form className={styles.times} onSubmit={submit}>
        <Field type="time" label={t('settings.notify.digest')} value={d} onChange={(e) => setD(e.target.value)} required />
        <Field type="time" label={t('settings.notify.quietFrom')} value={f} onChange={(e) => setF(e.target.value)} />
        <Field type="time" label={t('settings.notify.quietTo')} value={q} onChange={(e) => setQ(e.target.value)} />
        <Button type="submit" size="sm" loading={save.isPending} disabled={!dirty || half || !d}>{t('settings.notify.save')}</Button>
        {half && <p className={styles.note}>{t('settings.notify.quietBoth')}</p>}
        {save.isError && <p role="alert" className={styles.error}>{t(bad ? 'settings.notify.badTime' : 'settings.saveError')}</p>}
      </form>
    </SettingRow>
  );
}

/** Время уведомления о серии: выбор только на Pro, у остальных стоит стандартное и объяснение. */
function LeadRow() {
  const { t } = useTranslation('site');
  const settings = useNotifySettings().data;
  const put = usePutLead();
  if (!settings) return null;
  const values = [...new Set([...LEADS.filter((m) => m <= settings.max_lead_minutes), settings.lead_minutes])].sort((a, b) => a - b);
  const options = values.map((m) => ({ value: String(m), label: t('settings.notify.lead.value', { count: m }) }));
  return (
    <SettingRow title={t('settings.notify.lead.title')} hint={t(settings.custom_lead_allowed ? 'settings.notify.lead.hintPro' : 'settings.notify.lead.hintFree', { count: settings.default_lead_minutes })}>
      <Select label={t('settings.notify.lead.title')} hideLabel value={String(settings.lead_minutes)} options={options} disabled={!settings.custom_lead_allowed || put.isPending} onValueChange={(v) => put.mutate(Number(v))} />
      {put.isError && <p role="alert" className={styles.error}>{t('settings.saveError')}</p>}
    </SettingRow>
  );
}

/** Уведомления: главный выключатель, время дайджеста и тихие часы (как в боте хаба), время уведомления о серии и плашка «Откройте бота», если уведомление не дойдёт. */
export function NotificationsPanel() {
  const { t } = useTranslation('site');
  const profile = useProfile();
  const save = usePutSettings();
  const s = profile.data?.settings;
  if (!s) return null;
  return (
    <>
      <BotBanner />
      <SettingRow title={t('settings.notify.enabled')} hint={t('settings.notify.enabledHint')}>
        <Switch aria-label={t('settings.notify.enabled')} checked={s.notifications_enabled} disabled={save.isPending}
          onCheckedChange={(v) => save.mutate({ digest_time: s.digest_time, notifications_enabled: v, quiet_from: s.quiet_from ?? null, quiet_to: s.quiet_to ?? null })} />
      </SettingRow>
      <TimesRow key={`${s.digest_time}|${s.quiet_from ?? ''}|${s.quiet_to ?? ''}`} digest={s.digest_time} from={s.quiet_from} to={s.quiet_to} enabled={s.notifications_enabled} />
      <LeadRow />
      {save.isError && <p role="alert" className={styles.error}>{t('settings.saveError')}</p>}
    </>
  );
}
