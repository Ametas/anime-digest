import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { IdentifyScreen } from '../../features/identify';

export function IdentifyPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('nav.identify')} caption={t('identify.caption')} />
      <IdentifyScreen />
    </main>
  );
}
