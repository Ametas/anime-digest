import { LoginStage, loginErrorFromSearch, TelegramWidget } from '@anime-hub/shell';
import { Panel } from '@anime-hub/ui';
import type { i18n as I18n } from 'i18next';
import { useEffect, useState } from 'react';
import { I18nextProvider, useTranslation } from 'react-i18next';
import styles from './LoginPage.module.css';

interface WidgetConfig {
  bot_username: string;
  state: string;
}

/** Имя бота модерации и метка входа (метка же ставится в cookie ответом). Один запрос на страницу: повтор подменил бы метку. */
function useWidgetConfig(): { config: WidgetConfig | null; failed: boolean } {
  const [state, setState] = useState<{ config: WidgetConfig | null; failed: boolean }>({ config: null, failed: false });
  useEffect(() => {
    let alive = true;
    fetch('/api/v1/auth/admin/widget', { credentials: 'same-origin', cache: 'no-store' })
      .then((r) => (r.ok ? (r.json() as Promise<WidgetConfig>) : Promise.reject(new Error(String(r.status)))))
      .then((config) => { if (alive) setState({ config, failed: false }); })
      .catch(() => { if (alive) setState({ config: null, failed: true }); });
    return () => { alive = false; };
  }, []);
  return state;
}

function Content() {
  const { t } = useTranslation('login');
  const { config, failed } = useWidgetConfig();
  const error = loginErrorFromSearch(window.location.search);
  return (
    <LoginStage title={t('stage')} lead={t('lead')} chips={[t('chip')]}>
      <Panel title={t('title')} aside={t('hint')}>
        <div className={styles.form}>
          {error && <p role="alert" className={styles.error}>{t(`error.${error}`)}</p>}
          {!config && !failed && <p role="status">{t('loading')}</p>}
          {failed && <p role="alert" className={styles.error}>{t('unavailable')}</p>}
          {config && <TelegramWidget botUsername={config.bot_username} state={config.state} authUrl={`/api/v1/auth/admin/callback?state=${encodeURIComponent(config.state)}`} />}
        </div>
      </Panel>
    </LoginStage>
  );
}

/** Страница входа админа: отдельное приложение, чтобы сторонний скрипт виджета жил только здесь (docs/web-design.md, §6). */
export function LoginPage({ i18n }: { i18n: I18n }) {
  return (
    <I18nextProvider i18n={i18n}>
      <Content />
    </I18nextProvider>
  );
}
