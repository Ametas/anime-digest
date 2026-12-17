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

function CompactDemo() {
  const [status, setStatus] = useState('watching');
  const [rating, setRating] = useState('8');
  const statuses = ['watching', 'planned', 'completed', 'on_hold', 'dropped'].map((v) => ({ value: v, label: v }));
  const ratings = Array.from({ length: 10 }, (_, i) => ({ value: String(i + 1), label: String(i + 1) }));
  return (
    <div style={{ display: 'grid', gap: 12, maxWidth: 560 }}>
      <Segmented block size="sm" value={status} onValueChange={setStatus} options={statuses} aria-label="Статус" />
      <Segmented variant="pills" size="sm" value={rating} onValueChange={setRating} options={ratings} aria-label="Оценка" />
    </div>
  );
}

/** `size="sm"` и `block`: плотная панель дневника в шторке — статус на всю ширину и ряд оценок. */
export const Compact: StoryObj = { render: () => <CompactDemo /> };
