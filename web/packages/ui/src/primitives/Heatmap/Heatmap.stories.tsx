import type { Meta, StoryObj } from '@storybook/react-vite';
import { Heatmap } from './Heatmap';

const cells = Array.from({ length: 7 * 18 }, (_, i) => ({ key: String(i), value: (i * 7) % 5, title: `день ${i}: ${(i * 7) % 5}` }));
const meta = { title: 'Heatmap', component: Heatmap, args: { 'aria-label': 'Активность за 18 недель', cells, rowLabels: ['пн', '', 'ср', '', 'пт', '', ''], monthLabels: [{ column: 0, label: 'авг' }, { column: 5, label: 'сен' }, { column: 10, label: 'окт' }], legend: { less: 'меньше', more: 'больше' } } } satisfies Meta<typeof Heatmap>;
export default meta;
export const Default: StoryObj<typeof meta> = {};
