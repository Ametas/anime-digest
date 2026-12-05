import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button } from './Button';

const meta = { title: 'Button', component: Button, args: { children: 'Сохранить' } } satisfies Meta<typeof Button>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Outline: Story = {};
export const Fill: Story = { args: { variant: 'fill' } };
export const Ghost: Story = { args: { variant: 'ghost' } };
export const Danger: Story = { args: { variant: 'danger', children: 'Удалить' } };
export const Link: Story = { args: { variant: 'link', children: 'Магическая битва' } };
export const Radial: Story = { args: { radial: true, children: 'Серией больше' } };
export const Icon: Story = { args: { size: 'icon', children: '→', 'aria-label': 'Дальше' } };
export const Small: Story = { args: { size: 'sm' } };
export const Loading: Story = { args: { loading: true } };
export const Disabled: Story = { args: { disabled: true } };
