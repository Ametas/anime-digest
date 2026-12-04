import { useTranslation } from '@anime-hub/i18n';
import { StatsScreen } from '../../features/stats';

export function StatsPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <h1>{t('nav.stats')}</h1>
      <StatsScreen />
    </main>
  );
}
