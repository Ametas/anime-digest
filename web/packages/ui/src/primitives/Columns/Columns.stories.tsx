import type { Meta, StoryObj } from '@storybook/react-vite';
import { Columns } from './Columns';

const meta = { title: 'Columns', component: Columns, args: { 'aria-label': 'Серий по месяцам', highlightLast: true, items: [{ key: '1', label: 'авг', value: 13 }, { key: '2', label: 'сен', value: 10 }, { key: '3', label: 'окт', value: 18 }, { key: '4', label: 'ноя', value: 9 }] } } satisfies Meta<typeof Columns>;
export default meta;
export const Default: StoryObj<typeof meta> = {};
/** Рядом с крупным числом: без видимых подписей. */
export const Bare: StoryObj<typeof meta> = { args: { bare: true } };
