import type { Meta, StoryObj } from '@storybook/react-vite';
import { BrandMark } from './BrandMark';

const meta = { title: 'BrandMark', component: BrandMark, args: { children: 'A' } } satisfies Meta<typeof BrandMark>;
export default meta;
export const Default: StoryObj<typeof meta> = {};
export const Pro: StoryObj<typeof meta> = { args: { pro: true } };
export const Large: StoryObj<typeof meta> = { args: { size: 'lg' } };
