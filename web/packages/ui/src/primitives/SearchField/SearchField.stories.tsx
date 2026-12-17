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

function Compact() {
  const [value, setValue] = useState('');
  return <SearchField compact label="Поиск пользователя" clearLabel="Очистить" placeholder="Telegram ID, имя или @ник" value={value} onValueChange={setValue} />;
}

/** `compact` — компактная строка для списков внутри панелей (админка). */
export const CompactSize: StoryObj = { render: () => <Compact /> };

function Focused() {
  const [value, setValue] = useState('');
  return <SearchField label="Поиск аниме" clearLabel="Очистить" placeholder="Название тайтла" typer={['Врата Штейна', 'Ковбой Бибоп']} value={value} onValueChange={setValue} focusOnMount />;
}

/** `focusOnMount` — курсор сразу в поле (экран поиска); в фокусе вместо печатающихся примеров видна подсказка. */
export const FocusOnMount: StoryObj = { render: () => <Focused /> };
