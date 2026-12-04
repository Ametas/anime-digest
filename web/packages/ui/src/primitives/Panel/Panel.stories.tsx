import type { Meta, StoryObj } from '@storybook/react-vite';
import { Badge } from '../Badge';
import { Panel } from './Panel';

const meta = { title: 'Panel', component: Panel, args: { children: 'Содержимое панели' } } satisfies Meta<typeof Panel>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Plain: Story = {};
export const WithTitle: Story = { args: { title: 'Лимиты' } };
export const WithAside: Story = { args: { title: 'Тариф', aside: <Badge tone="pro">Pro</Badge> } };
