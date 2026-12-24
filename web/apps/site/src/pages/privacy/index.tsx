import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { PrivacyScreen } from '../../features/visits';

export function PrivacyPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('visits.privacy.title')} caption={t('visits.privacy.caption')} />
      <PrivacyScreen />
    </main>
  );
}
