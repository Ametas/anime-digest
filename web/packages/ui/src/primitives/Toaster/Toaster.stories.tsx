import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button } from '../Button';
import { Toaster, toast } from './Toaster';

const meta = { title: 'Toaster', component: Toaster } satisfies Meta<typeof Toaster>;
export default meta;

export const Basic: StoryObj = {
  render: () => <Button onClick={() => toast('Сохранено')}>Показать уведомление</Button>,
};
