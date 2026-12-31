import { UsagePanel, ConnectionsPanel } from '../../features/models';
import { Screen } from '../../shared/Screen';

export function ConnectionsPage() {
  return <Screen><UsagePanel /><ConnectionsPanel /></Screen>;
}
