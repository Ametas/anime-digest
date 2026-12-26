import type { Meta, StoryObj } from '@storybook/react-vite';
import { Section } from './Section';

const meta = { title: 'Section', component: Section, args: { title: 'Популярное сегодня', aside: '4 декабря', children: 'Содержимое раздела' } } satisfies Meta<typeof Section>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const WithoutAside: Story = { args: { aside: undefined } };
export const Plain: Story = { args: { plain: true, title: 'Любимое', aside: 'Все' } };
