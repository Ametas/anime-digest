import type { Meta, StoryObj } from '@storybook/react-vite';
import { Stat } from './Stat';

const meta = { title: 'Stat', component: Stat, args: { label: 'Просмотрено', value: '128', hint: 'за год' } } satisfies Meta<typeof Stat>;
export default meta;

export const Default: StoryObj<typeof meta> = {};
