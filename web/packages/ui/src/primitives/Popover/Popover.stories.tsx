import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button } from '../Button';
import { Popover } from './Popover';

const meta = { title: 'Popover', component: Popover } satisfies Meta<typeof Popover>;
export default meta;

export const Menu: StoryObj = {
  render: () => (
    <Popover label="Действия" trigger={<Button size="icon" aria-label="Действия">⋯</Button>}>
      <span>Что вы показываете</span>
      <Button variant="linkDanger" size="sm">Убрать из друзей</Button>
    </Popover>
  ),
};
