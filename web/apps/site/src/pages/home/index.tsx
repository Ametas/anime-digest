import { useTranslation } from '@anime-hub/i18n';
import { Badge, Panel } from '@anime-hub/ui';

export function HomePage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <h1>{t('nav.home')}</h1>
      <Panel title={t('home.panel')} aside={<Badge tone="off">W1</Badge>}>{t('home.hint')}</Panel>
    </main>
  );
}
