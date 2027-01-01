import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { ThemePicker } from './ThemePicker';

const options = [{ value: 'light', label: 'Светлая' }, { value: 'night', label: 'Тёмная' }, { value: 'amoled', label: 'AMOLED' }] as const;
const meta = { title: 'ThemePicker', component: ThemePicker } satisfies Meta<typeof ThemePicker>;
export default meta;

function Demo({ season }: { season: string }) {
  const [value, setValue] = useState<'light' | 'night' | 'amoled'>('amoled');
  return <ThemePicker aria-label="Тема" value={value} onValueChange={setValue} options={options} season={season} />;
}

export const Winter: StoryObj = { render: () => <Demo season="winter" /> };
export const Autumn: StoryObj = { render: () => <Demo season="autumn" /> };
