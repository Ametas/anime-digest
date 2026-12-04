import type { Meta, StoryObj } from '@storybook/react-vite';
import { CountUp } from './CountUp';

const meta = { title: 'CountUp', component: CountUp, args: { value: 321 } } satisfies Meta<typeof CountUp>;
export default meta;
export const Default: StoryObj<typeof meta> = {};
