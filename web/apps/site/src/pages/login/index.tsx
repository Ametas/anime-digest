import { useTranslation } from '@anime-hub/i18n';
import { Panel } from '@anime-hub/ui';
import { LoginForm } from '../../features/login';

export function LoginPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <h1>{t('title')}</h1>
      <Panel title={t('login.title')} aside={t('login.hint')}>
        <LoginForm />
      </Panel>
    </main>
  );
}
