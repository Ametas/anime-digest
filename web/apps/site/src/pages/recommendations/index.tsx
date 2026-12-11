import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { RecommendationsScreen } from '../../features/recommendations';

export function RecommendationsPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('nav.recommendations')} caption={t('recommendations.caption')} />
      <RecommendationsScreen />
    </main>
  );
}
