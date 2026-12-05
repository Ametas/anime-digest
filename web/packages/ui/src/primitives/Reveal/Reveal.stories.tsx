import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { Button } from '../Button';
import { Reveal } from './Reveal';

const meta = { title: 'Reveal', component: Reveal } satisfies Meta<typeof Reveal>;
export default meta;

function Demo() {
  const [open, setOpen] = useState(false);
  return (
    <div>
      <Button aria-expanded={open} onClick={() => setOpen(!open)}>Состав</Button>
      <Reveal open={open}><p style={{ padding: '16px 0' }}>Раскрывающийся блок выезжает по высоте.</p></Reveal>
    </div>
  );
}

export const Default: StoryObj = { render: () => <Demo /> };
