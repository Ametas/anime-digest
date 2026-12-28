import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import type { Period } from './period';
import { PeriodPicker, type PeriodPickerProps } from './PeriodPicker';

const meta = { title: 'PeriodPicker', component: PeriodPicker } satisfies Meta<typeof PeriodPicker>;
export default meta;

const labels = { firstYear: 'Год слева', secondYear: 'Год справа', wholeYear: 'Весь год', earlier: 'Годом раньше', later: 'Годом позже' };

function Demo({ quarters, start = null }: Pick<PeriodPickerProps, 'quarters'> & { start?: Period | null }) {
  const [value, setValue] = useState<Period | null>(start);
  return <PeriodPicker value={value} onValueChange={setValue} years={{ from: 1980, to: 2027 }} locale="ru" labels={labels} quarters={quarters} />;
}

/** Одно нажатие — один период, второе — диапазон до нового места. */
export const Seasons: StoryObj = { render: () => <Demo quarters={['Зима', 'Весна', 'Лето', 'Осень']} start={{ from: '2026-07', to: '2027-03' }} /> };

/** Без названий четвертей — только месяцы и год. */
export const Months: StoryObj = { render: () => <Demo /> };
