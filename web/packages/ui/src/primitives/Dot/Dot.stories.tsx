import type { Meta, StoryObj } from '@storybook/react-vite';
import { useAmbient } from '../../hooks/decor';
import { Dot } from './Dot';

const meta = { title: 'Dot', component: Dot } satisfies Meta<typeof Dot>;
export default meta;

function Demo() {
  useAmbient();
  return (
    <div style={{ display: 'grid', gap: 12 }}>
      {(['ok', 'warn', 'bad', 'off'] as const).map((tone) => <span key={tone}><Dot tone={tone} />{tone}</span>)}
      <span><Dot tone="accent" live />модель пишет</span>
    </div>
  );
}

export const Default: StoryObj = { render: () => <Demo /> };
