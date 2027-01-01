import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { DevLogin } from './DevLogin';
import { useLoginProviders } from './hooks';
import { MergeOffer } from './MergeOffer';
import type { LoginService } from './model';
import { AFTER_LINK, useLogin } from './useLogin';
import styles from './LoginForm.module.css';

/** Содержимое страницы входа: кнопки сервисов, ход входа, причина отказа и (в dev-сборке) вход-заглушка. Telegram первый: его аккаунт общий с ботом. */
export function LoginForm() {
  const { t } = useTranslation('site');
  const { phase, start, linking } = useLogin();
  const providers = useLoginProviders();
  const services: LoginService[] = ['telegram', ...(providers.data ?? [])];
  const busy = phase.kind === 'redirecting' || phase.kind === 'checking';
  if (phase.kind === 'merge') return <MergeOffer />;
  return (
    <div className={styles.form}>
      {phase.kind === 'failed' && <p role="alert" className={styles.error}>{t(`login.error.${phase.code}`)}</p>}
      {phase.kind === 'unavailable' && <p role="alert" className={styles.error}>{t('login.unavailable')}</p>}
      {phase.kind === 'checking' && <p role="status">{t('login.checking')}</p>}
      {linking ? (
        <Button variant="fill" onClick={() => window.location.assign(AFTER_LINK)}>{t('login.back')}</Button>
      ) : (
        services.map((service) => (
          <Button
            key={service}
            variant={service === 'telegram' ? 'fill' : 'outline'}
            loading={phase.kind === 'redirecting' && phase.service === service}
            disabled={busy}
            onClick={() => void start(service)}
          >
            {t('login.with', { service: t(`login.service.${service}`) })}
          </Button>
        ))
      )}
      {import.meta.env.DEV && <DevLogin />}
    </div>
  );
}
