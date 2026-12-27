import { FramesLink } from '../frames';
import { ConnectionsPanel } from './ConnectionsPanel';
import { SitePanel } from './SitePanel';
import { UsagePanel } from './UsagePanel';

/** Раздел «Модели»: сколько тратят подключения, кто отвечает на сайте, сами подключения и вход в проверку моделей на кадрах. */
export function ModelsScreen() {
  return (
    <>
      <UsagePanel />
      <SitePanel />
      <ConnectionsPanel />
      <FramesLink />
    </>
  );
}
