import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button } from './Button';

const meta = { title: 'Button', component: Button, args: { children: 'Сохранить' } } satisfies Meta<typeof Button>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Outline: Story = {};
export const Fill: Story = { args: { variant: 'fill' } };
export const Ghost: Story = { args: { variant: 'ghost' } };
export const Danger: Story = { args: { variant: 'danger', children: 'Удалить' } };
/** Название строки списка: растягивается на всю строку (родитель с `position: relative`), подсвечивает её целиком. */
export const Row: Story = { args: { variant: 'row', children: 'Магическая битва' }, decorators: [(Story) => <div style={{ position: 'relative', padding: '12px 16px', border: '1px solid var(--line)', width: 320 }}><Story /><p style={{ margin: '4px 0 0', color: 'var(--muted)', fontSize: 12 }}>Клик по любому месту строки</p></div>] };
export const Link: Story = { args: { variant: 'link', children: 'Магическая битва' } };
export const Radial: Story = { args: { radial: true, children: 'Серией больше' } };
export const Icon: Story = { args: { size: 'icon', children: '→', 'aria-label': 'Дальше' } };
export const IconSmall: Story = { args: { size: 'iconSm', children: '→', 'aria-label': 'Дальше' } };
export const Small: Story = { args: { size: 'sm' } };
export const Loading: Story = { args: { loading: true } };
export const Disabled: Story = { args: { disabled: true } };
