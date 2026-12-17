import type { Meta, StoryObj } from '@storybook/react-vite';
import { OverlayButton } from './OverlayButton';

const meta = { title: 'OverlayButton', component: OverlayButton, args: { 'aria-label': 'Открыть карточку' }, decorators: [(Story) => <div style={{ position: 'relative', height: 120, border: '1px dashed gray' }}><Story /></div>] } satisfies Meta<typeof OverlayButton>;
export default meta;
export const Default: StoryObj<typeof meta> = {};
/** `asChild`: вместо кнопки — ссылка на страницу (в приложении — `Link` роутера). */
export const AsLink: StoryObj<typeof meta> = { args: { asChild: true, children: <a href="#card" aria-label="Открыть карточку" /> } };
