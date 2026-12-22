import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { Select } from './Select';

const meta = { title: 'Select', component: Select } satisfies Meta<typeof Select>;
export default meta;

function Demo({ count }: { count: number }) {
  const options = Array.from({ length: count }, (_, i) => ({ value: String(i), label: i === 0 ? 'Все жанры' : `Жанр ${i}` }));
  const [value, setValue] = useState('0');
  return <Select label="Жанр" value={value} onValueChange={setValue} options={options} />;
}

export const Basic: StoryObj = { render: () => <Demo count={5} /> };
/** Длинные названия при узкой кнопке: список шире кнопки, значение переносится, ничего не обрезано. */
export const LongLabels: StoryObj = {
  render: () => (
    <div style={{ width: '14rem' }}>
      <Select label="Режим" value="b" onValueChange={() => {}} options={[
        { value: 'a', label: 'Автосбор с модерацией' },
        { value: 'b', label: 'Вручную (автосбор выключен, выпуски собираются кнопкой)' },
        { value: 'c', label: 'Автосбор, выходит без проверки' },
      ]} />
    </div>
  ),
};
/** Десять тысяч пунктов: в дереве лишь видимое окно, открытие мгновенное, выбранный стоит по центру. */
export const Virtualized: StoryObj = { render: () => <Demo count={10000} /> };
