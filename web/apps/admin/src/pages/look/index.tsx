import { useTranslation } from '@anime-hub/i18n';
import { Panel } from '@anime-hub/ui';
import { AppearanceForm } from '../../features/look';

export function LookPage() {
  const { t } = useTranslation('admin');
  return <Panel title={t('look.title')} flow><AppearanceForm /></Panel>;
}
