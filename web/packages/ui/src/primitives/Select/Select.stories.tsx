import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { Select } from './Select';

const meta = { title: 'Select', component: Select } satisfies Meta<typeof Select>;
export default meta;

function Demo() {
  const [value, setValue] = useState('all');
  return (
    <Select
      label="Жанр"
      value={value}
      onValueChange={setValue}
      options={[{ value: 'all', label: 'Все жанры' }, { value: '1', label: 'Комедия' }, { value: '2', label: 'Драма' }]}
    />
  );
}

export const Basic: StoryObj = { render: () => <Demo /> };
