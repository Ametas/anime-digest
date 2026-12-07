import type { Meta, StoryObj } from '@storybook/react-vite';
import { Badge } from './Badge';

const meta = { title: 'Badge', component: Badge, args: { children: 'Смотрю' } } satisfies Meta<typeof Badge>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Neutral: Story = {};
export const Ok: Story = { args: { tone: 'ok' } };
export const Warn: Story = { args: { tone: 'warn' } };
export const Bad: Story = { args: { tone: 'bad' } };
export const Off: Story = { args: { tone: 'off' } };
export const OnCover: Story = { args: { tone: 'fill', children: '★ 8' } };
export const Pro: Story = { args: { tone: 'pro', children: 'Pro' } };
