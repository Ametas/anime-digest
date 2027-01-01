import { useTranslation } from '@anime-hub/i18n';
import { Button, ExternalLink } from '@anime-hub/ui';
import { useDiaryBotUrl } from '../friends';
import { useLinkService } from '../login';
import { useNotifySettings } from './hooks';
import styles from './Notifications.module.css';

/**
 * Уведомления шлёт бот дневника, а он пишет только тому, кто его открывал и не блокировал. Если это не так, сайт говорит прямо и даёт ссылку на бота:
 * подписаться на серии можно и сейчас, но они дойдут только после старта бота. Тому, кто вошёл без Telegram, вместо бота предлагаем привязать Telegram:
 * бот, открытый сейчас, завёл бы второй дневник. Состояние перечитывается при возврате на вкладку.
 */
export function BotBanner() {
  const { t } = useTranslation('site');
  const reach = useNotifySettings().data?.bot_reachable;
  const botUrl = useDiaryBotUrl().data;
  const link = useLinkService();
  if (!reach || reach === 'ok') return null;
  return (
    <div role="status" className={styles.banner}>
      <p>{t(`settings.notify.bot.${reach}`)}</p>
      {reach === 'not_linked' && (
        <Button size="sm" variant="fill" loading={link.isPending} onClick={() => link.mutate('telegram')}>{t('settings.notify.bot.link')}</Button>
      )}
      {reach !== 'not_linked' && botUrl && <Button asChild size="sm" variant="fill"><ExternalLink href={botUrl}>{t('settings.notify.bot.open')}</ExternalLink></Button>}
    </div>
  );
}
