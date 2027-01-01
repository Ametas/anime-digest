import { useTranslation } from '@anime-hub/i18n';
import { useProfile } from '../session';
import { useNotifySettings } from './hooks';
import styles from './Notifications.module.css';

/** Коротко об уведомлениях для списка разделов. Главное — дойдут ли они: про это говорим раньше времени предупреждения. */
export function NotifySummary() {
  const { t } = useTranslation('site');
  const enabled = useProfile().data?.settings.notifications_enabled;
  const settings = useNotifySettings().data;
  if (enabled === false) return t('settings.summary.notifyOff');
  if (!settings) return null;
  if (settings.bot_reachable !== 'ok') return <span className={styles.warn}>{t(`settings.summary.notify.${settings.bot_reachable}`)}</span>;
  return settings.lead_minutes === 0 ? t('settings.summary.notifyNow') : t('settings.summary.notifyLead', { count: settings.lead_minutes });
}
