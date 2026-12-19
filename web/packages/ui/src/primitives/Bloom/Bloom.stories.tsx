import type { Meta, StoryObj } from '@storybook/react-vite';
import { Bloom } from './Bloom';

const meta = { title: 'Bloom', component: Bloom, args: { progress: 0.4 }, argTypes: { progress: { control: { type: 'range', min: 0, max: 1, step: 0.01 } } }, decorators: [(Story) => <div style={{ width: 260 }}><Story /></div>] } satisfies Meta<typeof Bloom>;
export default meta;

/** Ползунок `progress`: цветок раскрывается, поворачивается и к концу смешивается с акцентом. */
export const Default: StoryObj<typeof meta> = {};
export const Closed: StoryObj<typeof meta> = { args: { progress: 0 } };
export const Open: StoryObj<typeof meta> = { args: { progress: 1 } };
