import { ConnectionsPanel } from './ConnectionsPanel';
import { UsagePanel } from './UsagePanel';

/** Раздел «Модели»: сколько тратят подключения и сами подключения. */
export function ModelsScreen() {
  return (
    <>
      <UsagePanel />
      <ConnectionsPanel />
    </>
  );
}
