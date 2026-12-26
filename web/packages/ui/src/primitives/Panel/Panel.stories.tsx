import type { Meta, StoryObj } from '@storybook/react-vite';
import { Badge } from '../Badge';
import { Panel } from './Panel';

const meta = { title: 'Panel', component: Panel, args: { children: 'Содержимое панели' } } satisfies Meta<typeof Panel>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Plain: Story = {};
export const WithTitle: Story = { args: { title: 'Лимиты' } };
export const WithAside: Story = { args: { title: 'Тариф', aside: <Badge tone="pro">Pro</Badge> } };

/** `interactive`: карточка открывается целиком. */
export const Interactive: Story = { args: { title: 'Мира', interactive: true } };

/** `flow`: таблица, фильтры, форма и кнопка идут столбцом с ровными промежутками. */
export const Flow: Story = {
  args: {
    title: 'Платежи',
    flow: true,
    children: (
      <>
        <p>Пояснение под заголовком.</p>
        <div>Фильтры</div>
        <div>Таблица</div>
        <button type="button">Показать ещё</button>
      </>
    ),
  },
};
