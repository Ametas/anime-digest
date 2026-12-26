import type { Meta, StoryObj } from '@storybook/react-vite';
import { useRef, useState } from 'react';
import { OverlayButton } from '../OverlayButton';
import { Sheet } from '../Sheet';
import { Medallion, type MedallionProps } from './Medallion';

const meta = {
  title: 'Medallion', component: Medallion,
  args: { tone: 'rare', label: 'Редкая', mystery: true, artwork: btoa('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 160"><circle cx="80" cy="80" r="62" fill="#100b20" stroke="#91d3ff"/></svg>') },
} satisfies Meta<typeof Medallion>;
export default meta;
export const Mystery: StoryObj<typeof meta> = {};

export const Reveal: StoryObj<typeof meta> = { args: { motion: 'reveal' } };

function FlightDemo({ tone, label, artwork, mystery, dim }: MedallionProps) {
  const origin = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  const props = { tone, label, artwork, mystery, dim };
  return (
    <>
      <ul>
        <li style={{ position: 'relative', width: '9rem', listStyle: 'none' }}>
          <Medallion {...props} diskRef={origin} motion="preview" />
          <OverlayButton aria-label="Рассмотреть знак" aria-haspopup="dialog" onClick={() => setOpen(true)} />
        </li>
      </ul>
      <Sheet open={open} onOpenChange={setOpen} variant="popup" title={label} closeLabel="Закрыть">
        <Medallion {...props} origin={origin} returning={!open} motion="reveal" />
      </Sheet>
    </>
  );
}

/** В Controls можно подставить artwork из тестового API и выбрать tone. */
export const Flight: StoryObj<typeof meta> = {
  render: (args) => <FlightDemo {...args} />,
};

const tones = [['common', 'Обычная'], ['uncommon', 'Необычная'], ['rare', 'Редкая'], ['epic', 'Эпическая'], ['legendary', 'Легендарная'], ['mythic', 'Мифическая']] as const;

/** Все рамки в трёх размерах: наведите на карточку или перейдите к ней клавишей Tab. */
export const Wings: StoryObj<typeof meta> = {
  render: ({ artwork, mystery, dim }) => (
    <>
      {['4rem', '10rem', '13rem'].map((width) => (
        <ul key={width} style={{ display: 'flex', gap: '2rem', padding: 0 }}>
          {tones.map(([tone, label]) => (
            <li key={tone} style={{ position: 'relative', width, listStyle: 'none' }}>
              <Medallion {...{ artwork, mystery, dim, tone, label }} motion="preview" compact />
              <OverlayButton aria-label={label} />
            </li>
          ))}
        </ul>
      ))}
    </>
  ),
};
