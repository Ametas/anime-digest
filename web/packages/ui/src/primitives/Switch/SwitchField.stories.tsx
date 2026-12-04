import type { Meta, StoryObj } from '@storybook/react-vite';
import { SwitchField } from './SwitchField';

const meta = { title: 'SwitchField', component: SwitchField, args: { label: 'По франшизам', hint: 'Сезоны одной франшизы — одной строкой' } } satisfies Meta<typeof SwitchField>;
export default meta;

export const Default: StoryObj<typeof meta> = {};
export const WithoutHint: StoryObj<typeof meta> = { args: { hint: undefined, defaultChecked: true } };
