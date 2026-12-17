import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { RecommendationsScreen, useRecMode } from '../../features/recommendations';

export function RecommendationsPage() {
  const { t } = useTranslation('site');
  const [mode] = useRecMode();
  return (
    <main>
      <PageHeader title={t('nav.recommendations')} caption={t(mode === 'ai' ? 'recommendations.ai.caption' : 'recommendations.caption')} />
      <RecommendationsScreen />
    </main>
  );
}
