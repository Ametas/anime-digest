import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { EpisodePicker } from './EpisodePicker';

const meta = { title: 'EpisodePicker', component: EpisodePicker } satisfies Meta<typeof EpisodePicker>;
export default meta;

const labels = { zero: 'С нуля', last: 'Все серии', group: 'Выбор серии', slider: 'Серия', episode: (n: number) => `Серия ${n}`, minus10: '−10', plus10: '+10' };

function Demo({ max, available }: { max: number; available?: number }) {
  const [value, setValue] = useState(3);
  return <EpisodePicker value={value} max={max} available={available} onValueChange={setValue} labels={{ ...labels, unaired: (n) => `Серия ${n}: ещё не вышла` }} />;
}

export const Short: StoryObj = { render: () => <Demo max={12} /> };
/** Длиннее 60 серий: ползунок и «−10 / +10» вместо сетки. */
export const Long: StoryObj = { render: () => <Demo max={1100} /> };
/** Вышло 9 из 12: невышедшие серии подсвечены красным и не нажимаются. */
export const Airing: StoryObj = { render: () => <Demo max={12} available={9} /> };
