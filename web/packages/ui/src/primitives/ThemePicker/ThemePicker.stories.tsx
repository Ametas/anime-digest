import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { ContrastIcon, MoonIcon, SunIcon } from '../../icons';
import { ThemePicker } from './ThemePicker';

const options = [{ value: 'light', label: 'Светлая', icon: <SunIcon /> }, { value: 'night', label: 'Тёмная', icon: <MoonIcon /> }, { value: 'amoled', label: 'AMOLED', icon: <ContrastIcon /> }] as const;
const meta = { title: 'ThemePicker', component: ThemePicker } satisfies Meta<typeof ThemePicker>;
export default meta;

function Demo() {
  const [value, setValue] = useState<'light' | 'night' | 'amoled'>('amoled');
  return <ThemePicker aria-label="Тема" value={value} onValueChange={setValue} options={options} />;
}

export const Default: StoryObj = { render: () => <Demo /> };
