import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { SettingGroup } from '../SettingRow';
import { ChoiceCards } from './ChoiceCards';

const meta = { title: 'ChoiceCards', component: ChoiceCards } satisfies Meta<typeof ChoiceCards>;
export default meta;

const OPTIONS = ['Ая', 'Рэй', 'Юки', 'Кай'].map((name) => ({ value: name, label: name, content: <><b>{name}</b><small>пара слов о характере</small></> }));

function Demo({ layout }: { layout: 'grid' | 'row' | 'list' | 'tiles' }) {
  const [value, setValue] = useState('Ая');
  return <ChoiceCards aria-label="Маскот" layout={layout} value={value} onValueChange={setValue} options={OPTIONS} />;
}

export const Grid: StoryObj = { render: () => <Demo layout="grid" /> };
export const Row: StoryObj = { render: () => <Demo layout="row" /> };
export const List: StoryObj = { render: () => <Demo layout="list" /> };
export const Tiles: StoryObj = { render: () => <Demo layout="tiles" /> };
/** Внутри карточки настроек варианты становятся её строками. */
export const InGroup: StoryObj = { render: () => <SettingGroup title="Распознавание речи"><Demo layout="list" /></SettingGroup> };
