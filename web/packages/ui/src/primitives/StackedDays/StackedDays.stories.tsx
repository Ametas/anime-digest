import type { Meta, StoryObj } from '@storybook/react-vite';
import { StackedDays } from './StackedDays';

const days = Array.from({ length: 30 }, (_, i) => ({ key: String(i), label: `${i + 1}`, title: `${i + 1} декабря`, values: [Math.round(6 + 4 * Math.sin(i / 3)), i % 7 === 0 ? 0 : (i * 5) % 9] }));
const meta = { title: 'StackedDays', component: StackedDays, args: { 'aria-label': 'Посетители по дням', series: ['Вошедшие', 'Гости'], days } } satisfies Meta<typeof StackedDays>;
export default meta;
export const Default: StoryObj<typeof meta> = {};
export const OneSeries: StoryObj<typeof meta> = { args: { series: ['Визиты'], days: days.map((d) => ({ ...d, values: [d.values[0]!] })) } };
