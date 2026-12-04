import type { Meta, StoryObj } from '@storybook/react-vite';
import { ExternalLink } from './ExternalLink';

const meta = { title: 'ExternalLink', component: ExternalLink, args: { href: 'https://example.org', children: 'Смотреть' } } satisfies Meta<typeof ExternalLink>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Https: Story = {};
/** Небезопасная схема не превращается в ссылку. */
export const Unsafe: Story = { args: { href: 'javascript:alert(1)' } };
