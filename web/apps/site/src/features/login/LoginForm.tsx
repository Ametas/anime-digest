import { telegramCallbackPath } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { loginErrorFromSearch, TelegramWidget } from '@anime-hub/shell';
import { DevLogin } from './DevLogin';
import { useWidgetConfig } from './useWidgetConfig';
import styles from './LoginForm.module.css';

/** Содержимое страницы входа: ошибка прошлой попытки, виджет Telegram и (в dev-сборке) вход-заглушка. */
export function LoginForm() {
  const { t } = useTranslation('site');
  const widget = useWidgetConfig();
  const error = loginErrorFromSearch(window.location.search);
  return (
    <div className={styles.form}>
      {error && <p role="alert" className={styles.error}>{t(`login.error.${error}`)}</p>}
      {widget.isPending && <p role="status">{t('login.loading')}</p>}
      {widget.isError && <p role="alert" className={styles.error}>{t('login.unavailable')}</p>}
      {widget.data && <TelegramWidget botUsername={widget.data.bot_username} state={widget.data.state} authUrl={telegramCallbackPath(widget.data.state)} />}
      {import.meta.env.DEV && <DevLogin />}
    </div>
  );
}
