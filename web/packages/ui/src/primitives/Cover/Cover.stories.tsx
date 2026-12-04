import type { Meta, StoryObj } from '@storybook/react-vite';
import { Cover } from './Cover';

const meta = { title: 'Cover', component: Cover } satisfies Meta<typeof Cover>;
export default meta;

export const Palette: StoryObj = {
  render: () => (
    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(140px, 1fr))', gap: 16 }}>
      {Array.from({ length: 12 }, (_, i) => (
        <Cover key={i} seed={i} glyph="А" meta="ТВ · 2024" title={`Тайтл ${i + 1}`} />
      ))}
    </div>
  ),
};
