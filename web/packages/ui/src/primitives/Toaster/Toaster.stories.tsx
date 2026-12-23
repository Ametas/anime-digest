import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button } from '../Button';
import { Toaster, toast } from './Toaster';

const meta = { title: 'Toaster', component: Toaster } satisfies Meta<typeof Toaster>;
export default meta;

export const Basic: StoryObj = {
  render: () => (
    <div style={{ display: 'flex', gap: 8 }}>
      <Button onClick={() => toast('Черновик ждёт модератора')}>Сообщение</Button>
      <Button onClick={() => toast.success('«Фрирен» в дневнике', { action: { label: 'В дневник', onClick: () => {} } })}>Получилось</Button>
      <Button onClick={() => toast.error('Не удалось сохранить. Попробуйте ещё раз.')}>Ошибка</Button>
    </div>
  ),
};
