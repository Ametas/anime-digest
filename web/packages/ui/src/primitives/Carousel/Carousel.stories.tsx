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

export const Profile: StoryObj = {
  render: () => (
    <Carousel heading={<h3>Сейчас смотрю</h3>} label="Сейчас смотрю" prevLabel="Назад" nextLabel="Дальше">
      {Array.from({ length: 6 }, (_, i) => <li key={i} style={{ aspectRatio: '2 / 3', background: 'var(--s2)', borderRadius: 'var(--r-lg)', padding: 12 }}>Тайтл {i + 1}</li>)}
    </Carousel>
  ),
};
