import type { Meta, StoryObj } from '@storybook/react-vite';
import { Bars } from './Bars';

const meta = {
  title: 'Bars',
  component: Bars,
  args: { 'aria-label': 'Жанры', items: [{ key: 'c', label: 'Комедия', value: 12 }, { key: 'd', label: 'Драма', value: 7 }, { key: 'f', label: 'Фэнтези', value: 3 }] },
} satisfies Meta<typeof Bars>;
export default meta;

export const Default: StoryObj<typeof meta> = {};
