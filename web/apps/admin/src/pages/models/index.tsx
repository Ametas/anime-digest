import { ChannelModels } from '../../features/editorial';
import { FramePickersPanel } from '../../features/frames';
import { SitePanel, SpendBrief } from '../../features/models';
import { Screen } from '../../shared/Screen';
import { Aside, Split } from '../../shared/Split';
import { Stack } from '../../shared/Stack';

/** «Кто за что отвечает»: все роли моделей на одном экране, рядом — во что они обходятся. */
export function ModelsPage() {
  return (
    <Screen>
      <Split kind="side">
        <Stack><SitePanel /><ChannelModels /><FramePickersPanel /></Stack>
        <Aside id="spend"><SpendBrief /></Aside>
      </Split>
    </Screen>
  );
}
