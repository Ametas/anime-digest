import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button } from '../Button';
import { Popover } from './Popover';

const meta = { title: 'Popover', component: Popover } satisfies Meta<typeof Popover>;
export default meta;

/** `wide` — широкая панель выбора с кнопками внизу. */
export const Wide: StoryObj = {
  render: () => (
    <Popover size="wide" label="Жанры" trigger={<Button>Жанры</Button>} footer={<Button variant="fill" size="sm">Показать</Button>}>
      <span>Содержимое прокручивается, кнопки внизу остаются на месте.</span>
    </Popover>
  ),
};

export const Menu: StoryObj = {
  render: () => (
    <Popover label="Действия" trigger={<Button size="icon" aria-label="Действия">⋯</Button>}>
      <span>Что вы показываете</span>
      <Button variant="linkDanger" size="sm">Убрать из друзей</Button>
    </Popover>
  ),
};
