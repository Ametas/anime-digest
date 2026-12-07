import type { Meta, StoryObj } from '@storybook/react-vite';
import { SkeletonRows, SkeletonTiles } from './Skeletons';

const meta = { title: 'Skeletons', component: SkeletonTiles } satisfies Meta<typeof SkeletonTiles>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Tiles: Story = { args: { count: 5 } };
export const DenseTiles: Story = { args: { count: 8, compact: true } };
export const Rows: StoryObj = { render: () => <SkeletonRows rows={4} /> };
