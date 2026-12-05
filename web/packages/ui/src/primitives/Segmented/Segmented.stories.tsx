import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { Segmented } from './Segmented';

const options = [
  { value: 'month', label: 'Месяц' },
  { value: 'year', label: 'Год' },
  { value: 'all', label: 'Всё время' },
] as const;

const meta = { title: 'Segmented', component: Segmented } satisfies Meta<typeof Segmented>;
export default meta;

function PeriodDemo() {
  const [value, setValue] = useState<(typeof options)[number]['value']>('month');
  return <Segmented value={value} onValueChange={setValue} options={options} aria-label="Период" />;
}

export const Period: StoryObj = { render: () => <PeriodDemo /> };

function PillsDemo() {
  const [value, setValue] = useState('watching');
  const statuses = ['watching', 'planned', 'completed', 'on_hold', 'dropped'].map((v) => ({ value: v, label: v }));
  return <div style={{ width: 260 }}><Segmented variant="pills" value={value} onValueChange={setValue} options={statuses} aria-label="Статус" /></div>;
}

export const Pills: StoryObj = { render: () => <PillsDemo /> };
