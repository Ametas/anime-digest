import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { AutoHeight } from './AutoHeight';

const meta = { title: 'AutoHeight', component: AutoHeight } satisfies Meta<typeof AutoHeight>;
export default meta;

function Demo() {
  const [n, setN] = useState(2);
  return (
    <div>
      <button type="button" onClick={() => setN(n === 2 ? 6 : 2)}>toggle</button>
      <AutoHeight>{Array.from({ length: n }, (_, i) => <p key={i}>{`Строка ${i + 1}`}</p>)}</AutoHeight>
    </div>
  );
}

/** Кнопка меняет число строк: высота блока подстраивается плавно. */
export const Default: StoryObj<typeof meta> = { render: () => <Demo /> };
