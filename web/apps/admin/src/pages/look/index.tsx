import { Panel } from '@anime-hub/ui';
import { AppearanceForm } from '../../features/look';
import { Screen } from '../../shared/Screen';

export function LookPage() {
  return <Screen><Panel flow><AppearanceForm /></Panel></Screen>;
}
