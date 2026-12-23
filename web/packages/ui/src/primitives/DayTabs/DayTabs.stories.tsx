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

const loads = [1, 2, 3, 4, 0, 5, 2];
function LoadDemo() {
  const [value, setValue] = useState('1');
  return <DayTabs aria-label="Неделя" value={value} onValueChange={setValue} days={days.map((d, i) => ({ ...d, number: String(loads[i]), note: 'поста', load: { filled: loads[i]!, total: 3, tone: loads[i]! > 4 ? 'bad' : loads[i]! > 3 ? 'warn' : 'normal' } }))}>Содержимое дня</DayTabs>;
}
/** Загрузка дня делениями: норма три, лишние деления добавляются и меняют цвет. */
export const WithLoad: StoryObj = { render: () => <LoadDemo /> };

/** Пока неделя не известна (часовой пояс, данные): те же карточки дней полосками. */
export const Loading: StoryObj = { render: () => <DayTabsSkeleton /> };
