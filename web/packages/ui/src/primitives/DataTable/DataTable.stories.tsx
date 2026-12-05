import type { Meta, StoryObj } from '@storybook/react-vite';
import { DataTable } from './DataTable';

const meta = {
  title: 'DataTable',
  component: DataTable,
  args: {
    'aria-label': 'Платежи',
    columns: [{ key: 'when', label: 'Когда' }, { key: 'sum', label: 'Сумма', numeric: true }],
    rows: [{ key: '1', cells: ['5 дек', '299'] }, { key: '2', cells: ['4 дек', '99'], dim: true }],
  },
} satisfies Meta<typeof DataTable>;
export default meta;
export const Default: StoryObj<typeof meta> = {};
