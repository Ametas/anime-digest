import { ConnectionsPanel } from './ConnectionsPanel';
import { SitePanel } from './SitePanel';
import { UsagePanel } from './UsagePanel';

/** Раздел «Модели»: сколько тратят подключения, кто отвечает на сайте и сами подключения. */
export function ModelsScreen() {
  return (
    <>
      <UsagePanel />
      <SitePanel />
      <ConnectionsPanel />
    </>
  );
}
