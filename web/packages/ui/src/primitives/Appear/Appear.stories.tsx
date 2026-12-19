import type { Meta, StoryObj } from '@storybook/react-vite';
import { Appear } from './Appear';

const meta = { title: 'Appear', component: Appear, args: { children: 'Блок проявится, когда попадёт в окно' } } satisfies Meta<typeof Appear>;
export default meta;

export const Default: StoryObj<typeof meta> = {};
/** Лесенка: у соседей растёт задержка. */
export const Stagger: StoryObj<typeof meta> = {
  render: () => <div style={{ display: 'grid', gap: 12 }}>{[0, 1, 2].map((i) => <Appear key={i} delay={i * 90}>{`Блок ${i + 1}`}</Appear>)}</div>,
};
