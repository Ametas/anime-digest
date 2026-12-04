import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { SearchField } from './SearchField';

const meta = { title: 'SearchField', component: SearchField } satisfies Meta<typeof SearchField>;
export default meta;

function Demo() {
  const [value, setValue] = useState('');
  return <SearchField label="Поиск аниме" clearLabel="Очистить" shortcut="/" placeholder="Название тайтла" value={value} onValueChange={setValue} />;
}

export const Default: StoryObj = { render: () => <Demo /> };
