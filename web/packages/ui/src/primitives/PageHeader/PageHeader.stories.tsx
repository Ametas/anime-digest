import type { Meta, StoryObj } from '@storybook/react-vite';
import { PageHeader } from './PageHeader';

const meta = { title: 'PageHeader', component: PageHeader, args: { title: 'Главная', caption: 'дайджесты, популярное и новости паблика' } } satisfies Meta<typeof PageHeader>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const WithoutCaption: Story = { args: { caption: undefined } };
