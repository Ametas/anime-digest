import type { Meta, StoryObj } from '@storybook/react-vite';
import { SkeletonCards, SkeletonList, SkeletonSettings, SkeletonText } from './SkeletonShapes';

const meta = { title: 'Skeleton/Shapes', component: SkeletonList } satisfies Meta<typeof SkeletonList>;
export default meta;

export const ListCovers: StoryObj<typeof meta> = { args: { rows: 4, thumb: 'cover', trailing: true } };
export const ListAvatars: StoryObj<typeof meta> = { args: { rows: 3, thumb: 'round' } };
export const Cards: StoryObj<typeof meta> = { render: () => <SkeletonCards count={6} /> };
export const Rail: StoryObj<typeof meta> = { render: () => <SkeletonCards count={6} rail /> };
export const Text: StoryObj<typeof meta> = { render: () => <SkeletonText lines={4} /> };
export const Settings: StoryObj<typeof meta> = { render: () => <SkeletonSettings rows={4} /> };
