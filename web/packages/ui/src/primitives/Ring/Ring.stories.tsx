import type { Meta, StoryObj } from '@storybook/react-vite';
import { Ring } from './Ring';

const meta = { title: 'Ring', component: Ring, args: { value: 0.92, 'aria-label': '9,2 из 10', children: '9,2' } } satisfies Meta<typeof Ring>;
export default meta;
export const Default: StoryObj<typeof meta> = {};
