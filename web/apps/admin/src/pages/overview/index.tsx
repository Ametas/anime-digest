import { useTranslation } from '@anime-hub/i18n';
import { Panel } from '@anime-hub/ui';
import { ADMIN_BUNDLE_MARKER } from '../../marker';

export function OverviewPage() {
  const { t } = useTranslation('admin');
  return (
    <main data-bundle={ADMIN_BUNDLE_MARKER}>
      <h1>{t('nav.overview')}</h1>
      <Panel title={t('overview.panel')}>{t('overview.hint')}</Panel>
    </main>
  );
}
