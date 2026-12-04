import { Panel } from '@anime-hub/ui';
import type { i18n as I18n } from 'i18next';
import { I18nextProvider, useTranslation } from 'react-i18next';

function Content() {
  const { t } = useTranslation('login');
  return (
    <main>
      <h1>{t('title')}</h1>
      <Panel>{t('hint')}</Panel>
    </main>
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
