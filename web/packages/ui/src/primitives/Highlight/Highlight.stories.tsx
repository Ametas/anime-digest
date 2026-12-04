import type { Meta, StoryObj } from '@storybook/react-vite';
import { Highlight } from './Highlight';

const meta = { title: 'Highlight', component: Highlight, args: { text: 'Провожающая в последний путь Фрирен', query: 'фрирен' } } satisfies Meta<typeof Highlight>;
export default meta;
export const Default: StoryObj<typeof meta> = {};
