import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { Button } from '../Button';
import { LiveList } from './LiveList';

const meta = { title: 'LiveList', component: LiveList, args: { items: [] } } satisfies Meta<typeof LiveList>;
export default meta;

function Demo() {
  const [items, setItems] = useState(['Выпуск ждёт одобрения', 'Три темы', 'Карантин']);
  const row = (name: string) => (
    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '12px 0' }}>
      {name}<Button size="sm" onClick={() => setItems((s) => s.filter((x) => x !== name))}>Готово</Button>
    </div>
  );
  return (
    <div style={{ maxWidth: 420 }}>
      <LiveList aria-label="Дела" items={items.map((name) => ({ key: name, node: row(name) }))} />
      <Button onClick={() => setItems((s) => [`Новое ${s.length + 1}`, ...s])}>Добавить</Button>
    </div>
  );
}

export const Default: StoryObj = { args: { items: [] }, render: () => <Demo /> };
