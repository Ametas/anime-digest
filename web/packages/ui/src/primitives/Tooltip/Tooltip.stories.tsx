import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button } from '../Button';
import { Tooltip } from './Tooltip';

const meta = { title: 'Tooltip', component: Tooltip } satisfies Meta<typeof Tooltip>;
export default meta;

export const OnButton: StoryObj = {
  render: () => (
    <Tooltip content="Подсказка к кнопке">
      <Button>Наведи или сфокусируй</Button>
    </Tooltip>
  ),
};
