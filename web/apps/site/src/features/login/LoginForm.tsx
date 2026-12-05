import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { DevLogin } from './DevLogin';
import { useTelegramLogin } from './useTelegramLogin';
import styles from './LoginForm.module.css';

/** Содержимое страницы входа: кнопка «Войти через Telegram», ход входа, причина отказа и (в dev-сборке) вход-заглушка. */
export function LoginForm() {
  const { t } = useTranslation('site');
  const { phase, start } = useTelegramLogin();
  const busy = phase.kind === 'redirecting' || phase.kind === 'checking';
  return (
    <div className={styles.form}>
      {phase.kind === 'failed' && <p role="alert" className={styles.error}>{t(`login.error.${phase.code}`)}</p>}
      {phase.kind === 'unavailable' && <p role="alert" className={styles.error}>{t('login.unavailable')}</p>}
      {phase.kind === 'checking' && <p role="status">{t('login.checking')}</p>}
      <Button variant="fill" loading={busy} onClick={() => void start()}>
        {t('login.button')}
      </Button>
      {import.meta.env.DEV && <DevLogin />}
    </div>
  );
}
