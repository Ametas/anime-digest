import { useTranslation } from '@anime-hub/i18n';
import { TariffScreen } from '../../features/plan';

export function ProPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <h1>{t('nav.pro')}</h1>
      <TariffScreen />
    </main>
  );
}
