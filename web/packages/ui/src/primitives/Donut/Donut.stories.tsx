import type { Meta, StoryObj } from '@storybook/react-vite';
import { Donut } from './Donut';

const meta = { title: 'Donut', component: Donut, args: { 'aria-label': 'Статусы', total: '13', parts: [{ key: 'a', label: 'Смотрю', value: 5 }, { key: 'b', label: 'В планах', value: 3 }, { key: 'c', label: 'Просмотрено', value: 5 }, { key: 'd', label: 'Брошено', value: 0 }] } } satisfies Meta<typeof Donut>;
export default meta;
export const Default: StoryObj<typeof meta> = {};
