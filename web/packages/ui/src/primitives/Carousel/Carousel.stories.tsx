import type { Meta, StoryObj } from '@storybook/react-vite';
import { Carousel } from './Carousel';

const meta = { title: 'Carousel', component: Carousel } satisfies Meta<typeof Carousel>;
export default meta;

export const Default: StoryObj = {
  render: () => (
    <Carousel label="Тайтлы франшизы" prevLabel="Назад" nextLabel="Дальше">
      {Array.from({ length: 12 }, (_, i) => <li key={i} style={{ height: 160, background: 'var(--s2)', borderRadius: 'var(--r-sm)', padding: 12 }}>Сезон {i + 1}</li>)}
    </Carousel>
  ),
};
