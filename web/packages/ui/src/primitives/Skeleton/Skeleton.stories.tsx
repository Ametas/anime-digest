import type { Meta, StoryObj } from '@storybook/react-vite';
import { Skeleton } from './Skeleton';

const meta = { title: 'Skeleton', component: Skeleton } satisfies Meta<typeof Skeleton>;
export default meta;
export const Line: StoryObj<typeof meta> = { args: { width: '60%' } };
export const Cover: StoryObj<typeof meta> = { args: { shape: 'cover', width: '56px' } };
