import type { Meta, StoryObj } from '@storybook/react-vite';
import { Placeholder } from './Placeholder';

const meta = { title: 'Placeholder', component: Placeholder, args: { title: 'Лента паблика', label: 'Скоро', children: 'Новости из канала появятся здесь.' } } satisfies Meta<typeof Placeholder>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const WithoutTitle: Story = { args: { title: undefined } };
export const WithoutHint: Story = { args: { children: undefined } };
