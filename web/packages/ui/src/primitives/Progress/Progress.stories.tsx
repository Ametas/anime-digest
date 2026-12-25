import type { Meta, StoryObj } from '@storybook/react-vite';
import { Progress } from './Progress';

const meta = { title: 'Progress', component: Progress, args: { value: 40, 'aria-label': 'Занято мест' } } satisfies Meta<typeof Progress>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Normal: Story = {};
/** Выделен отрезок: сезон рассказал главы с 40-й по 55-ю сотую часть, раньше — прошлые сезоны. */
export const Range: Story = { args: { value: 55, from: 40 } };
export const Warn: Story = { args: { value: 85, tone: 'warn' } };
export const Bad: Story = { args: { value: 100, tone: 'bad' } };
