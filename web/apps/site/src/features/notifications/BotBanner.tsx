import { useTranslation } from '@anime-hub/i18n';
import { Button, ExternalLink } from '@anime-hub/ui';
import { useDiaryBotUrl } from '../friends';
import { useNotifySettings } from './hooks';
import styles from './Notifications.module.css';

/**
 * Уведомления шлёт бот дневника, а он пишет только тому, кто его открывал и не блокировал. Если это не так, сайт говорит прямо и даёт ссылку на бота:
 * подписаться на серии можно и сейчас, но они дойдут только после старта бота. Состояние перечитывается при возврате на вкладку.
 */
export function BotBanner() {
  const { t } = useTranslation('site');
  const reach = useNotifySettings().data?.bot_reachable;
  const botUrl = useDiaryBotUrl().data;
  if (!reach || reach === 'ok') return null;
  return (
    <div role="status" className={styles.banner}>
      <p>{t(`settings.notify.bot.${reach}`)}</p>
      {botUrl && <Button asChild size="sm" variant="fill"><ExternalLink href={botUrl}>{t('settings.notify.bot.open')}</ExternalLink></Button>}
    </div>
  );
}
