import type { Meta, StoryObj } from '@storybook/react-vite';
import { EmptyState } from './EmptyState';

const meta = { title: 'EmptyState', component: EmptyState, args: { title: 'Здесь пока пусто', children: 'Добавьте тайтл через поиск.' } } satisfies Meta<typeof EmptyState>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
