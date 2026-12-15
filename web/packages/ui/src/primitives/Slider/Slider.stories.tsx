import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { Slider } from './Slider';

const meta = { title: 'Slider', component: Slider } satisfies Meta<typeof Slider>;
export default meta;

function Demo() {
  const [value, setValue] = useState(1);
  return <Slider label="Масштаб" min={1} max={4} step={0.05} value={value} valueLabel={`${value.toFixed(2)}×`} onValueChange={setValue} />;
}

export const Basic: StoryObj = { render: () => <Demo /> };
