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
