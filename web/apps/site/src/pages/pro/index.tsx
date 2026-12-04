import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { TariffScreen } from '../../features/plan';

export function ProPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('nav.pro')} caption={t('plan.caption')} />
      <TariffScreen />
    </main>
  );
}
