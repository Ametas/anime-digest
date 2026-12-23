import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { Chip } from './Chip';

const meta = { title: 'Chip', component: Chip } satisfies Meta<typeof Chip>;
export default meta;

function Demo({ dim, size }: { dim?: boolean; size?: 'sm' }) {
  const [on, setOn] = useState(true);
  return <Chip pressed={on} onPressedChange={setOn} count="2" dim={dim} size={size}>Магическая битва</Chip>;
}

export const Default: StoryObj = { render: () => <Demo /> };
export const Dim: StoryObj = { render: () => <Demo dim /> };
export const Small: StoryObj = { render: () => <Demo size="sm" /> };
