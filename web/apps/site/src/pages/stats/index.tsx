import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { StatsScreen } from '../../features/stats';

export function StatsPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('nav.stats')} />
      <StatsScreen />
    </main>
  );
}
