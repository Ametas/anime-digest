import type { Meta, StoryObj } from '@storybook/react-vite';
import { CompareTable } from './CompareTable';

const meta = { title: 'CompareTable', component: CompareTable, args: { 'aria-label': 'Free и Pro', corner: 'Возможность', columns: [{ key: 'free', label: 'Free', highlight: true }, { key: 'pro', label: 'Pro' }], rows: [{ key: 'a', label: 'Записей в дневнике', cells: ['300', 'без лимита'] }, { key: 'b', label: 'Друзей', cells: ['10', '100'] }] } } satisfies Meta<typeof CompareTable>;
export default meta;
export const Default: StoryObj<typeof meta> = {};
