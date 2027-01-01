import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { Checkbox } from './Checkbox';

const meta = { title: 'Checkbox', component: Checkbox, args: { label: 'Выбрать', checked: false, onCheckedChange: () => {} } } satisfies Meta<typeof Checkbox>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Interactive: Story = {
  render: function Render(args) {
    const [checked, setChecked] = useState(false);
    return <Checkbox {...args} checked={checked} onCheckedChange={setChecked} />;
  },
};
export const Checked: Story = { args: { checked: true } };
export const Disabled: Story = { args: { disabled: true } };
