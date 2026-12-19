import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { DayTabs, DayTabsSkeleton } from './DayTabs';

const days = ['пн', 'вт', 'ср', 'чт', 'пт', 'сб', 'вс'].map((weekday, i) => ({ value: String(i), weekday, number: String(30 + i), note: `${i % 3} серии`, today: i === 4 }));

const meta = { title: 'DayTabs', component: DayTabs } satisfies Meta<typeof DayTabs>;
export default meta;

function WeekDemo() {
  const [value, setValue] = useState('4');
  return <DayTabs aria-label="Неделя" days={days} value={value} onValueChange={setValue}>Содержимое дня</DayTabs>;
}

export const Week: StoryObj = { render: () => <WeekDemo /> };

/** Пока неделя не известна (часовой пояс, данные): те же карточки дней полосками. */
export const Loading: StoryObj = { render: () => <DayTabsSkeleton /> };
