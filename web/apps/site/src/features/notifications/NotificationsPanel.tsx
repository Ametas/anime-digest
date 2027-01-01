import { useTranslation } from '@anime-hub/i18n';
import { Button, Select, SettingGroup, SettingRow, Switch } from '@anime-hub/ui';
import { useProfile } from '../session';
import { BotBanner } from './BotBanner';
import { useNotifySettings, usePutLead, useSubscriptions } from './hooks';
import { leadLabel } from './leadLabel';
import styles from './Notifications.module.css';
import { SubscriptionsList } from './SubscriptionsList';
import { TimeField } from './TimeField';
import { type NotifyValues, useNotifyForm } from './useNotifyForm';
import { useSubsCount } from './useSubsCount';

/** Варианты «за сколько минут до выхода»: ряд из бота; 0 — в момент выхода. Предел и доступность решает API. */
const LEADS = [0, 5, 10, 15, 30, 45, 60, 90, 120, 180] as const;

/** За сколько предупреждать о серии: выбор только на Pro, у остальных — стандартное время и объяснение. */
function LeadRow() {
  const { t } = useTranslation('site');
  const settings = useNotifySettings().data;
  const put = usePutLead();
  if (!settings) return null;
  const title = t('settings.notify.lead.title');
  if (!settings.custom_lead_allowed) return <SettingRow title={title} hint={t('settings.notify.lead.hintFree')} value={leadLabel(t, settings.default_lead_minutes)} />;
  const values = [...new Set([...LEADS.filter((m) => m <= settings.max_lead_minutes), settings.lead_minutes])].sort((a, b) => a - b);
  return (
    <SettingRow title={title} hint={put.isError && <span role="alert" className={styles.error}>{t('settings.saveError')}</span>}>
      <Select label={title} hideLabel value={String(settings.lead_minutes)} options={values.map((m) => ({ value: String(m), label: leadLabel(t, m) }))} disabled={put.isPending} onValueChange={(v) => put.mutate(Number(v))} />
    </SettingRow>
  );
}

export interface NotificationsPanelProps {
  /** Открыть подписки отдельным экраном; нет — список стоит здесь же. */
  onSubs?: () => void;
  /** Перейти к выбору часового пояса. */
  onZone: () => void;
}

function Panel({ saved, zone, onSubs, onZone }: NotificationsPanelProps & { saved: NotifyValues; zone: string }) {
  const { t } = useTranslation('site');
  const { values: v, change, setQuiet, error } = useNotifyForm(saved);
  const count = useSubsCount(useSubscriptions().data);
  const off = !v.notifications_enabled;
  const quiet = Boolean(v.quiet_from && v.quiet_to);
  return (
    <>
      <BotBanner />
      <SettingGroup error={error && t(error === 'badTime' ? 'settings.notify.badTime' : 'settings.saveError')}>
        <SettingRow title={t('settings.notify.enabled')} hint={t('settings.notify.enabledHint')}>
          <Switch aria-label={t('settings.notify.enabled')} checked={v.notifications_enabled} onCheckedChange={(on) => change({ notifications_enabled: on })} />
        </SettingRow>
      </SettingGroup>
      <SettingGroup title={t('settings.notify.episodes')} disabled={off}>
        <LeadRow />
        {onSubs && <SettingRow title={t('settings.notify.subs.short')} value={count} onOpen={onSubs} />}
      </SettingGroup>
      {!onSubs && <SubscriptionsList titled disabled={off} />}
      <SettingGroup
        title={t('settings.notify.times')}
        disabled={off}
        note={<>{t('settings.notify.zone', { zone })} <Button variant="link" className={styles.zone} onClick={onZone}>{t('settings.notify.zoneChange')}</Button></>}
      >
        <SettingRow title={t('settings.notify.digest')}>
          <TimeField label={t('settings.notify.digest')} value={v.digest_time} onSave={(digest_time) => change({ digest_time })} />
        </SettingRow>
        <SettingRow title={t('settings.notify.quiet')} hint={t('settings.notify.quietHint')}>
          <Switch aria-label={t('settings.notify.quiet')} checked={quiet} onCheckedChange={setQuiet} />
        </SettingRow>
        {quiet && (
          <SettingRow title={t('settings.notify.quietSpan')}>
            <TimeField label={t('settings.notify.quietFrom')} value={v.quiet_from!} onSave={(quiet_from) => change({ quiet_from })} />
            <span className={styles.till} aria-hidden="true">{t('settings.notify.till')}</span>
            <TimeField label={t('settings.notify.quietTo')} value={v.quiet_to!} onSave={(quiet_to) => change({ quiet_to })} />
          </SettingRow>
        )}
      </SettingGroup>
    </>
  );
}

/** Уведомления: главный выключатель, время предупреждения о серии, подписки, дайджест и тихие часы (те же настройки, что в боте хаба). Сохраняются сами. */
export function NotificationsPanel(props: NotificationsPanelProps) {
  const profile = useProfile().data;
  return profile?.settings ? <Panel {...props} saved={profile.settings} zone={profile.timezone} /> : null;
}
