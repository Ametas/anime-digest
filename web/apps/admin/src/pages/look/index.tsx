import { useTranslation } from '@anime-hub/i18n';
import { Panel } from '@anime-hub/ui';
import { AppearanceForm } from '../../features/look';
import { Screen } from '../../shared/Screen';

export function LookPage() {
  const { t } = useTranslation('admin');
  return <Screen><Panel title={t('look.title')} flow><AppearanceForm /></Panel></Screen>;
}
