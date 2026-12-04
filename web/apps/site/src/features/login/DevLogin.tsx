import { Button } from '@anime-hub/ui';
import { useTranslation } from '@anime-hub/i18n';
import { useState } from 'react';

/** Вход-заглушка для разработки: только в dev-сборке (в продакшен-бандл не попадает, проверяет bundle-guard). */
export function DevLogin() {
  const { t } = useTranslation('site');
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  async function signIn() {
    setBusy(true);
    setFailed(false);
    const response = await fetch('/api/v1/auth/dev-login', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'X-Requested-With': 'anime-hub' },
    }).catch(() => null);
    if (response?.ok) window.location.assign('/');
    else {
      setFailed(true);
      setBusy(false);
    }
  }
  return (
    <>
      <Button variant="fill" loading={busy} onClick={() => void signIn()}>
        {t('login.dev')}
      </Button>
      {failed && <p role="alert">{t('login.devFailed')}</p>}
    </>
  );
}
