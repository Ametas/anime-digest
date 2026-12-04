import type { Meta, StoryObj } from '@storybook/react-vite';
import { Switch } from '../Switch';
import { SettingRow } from './SettingRow';

const meta = { title: 'SettingRow', component: SettingRow, args: { title: 'По франшизам', hint: 'Сезоны одной франшизы — одной строкой в списке.', children: <Switch aria-label="По франшизам" defaultChecked /> } } satisfies Meta<typeof SettingRow>;
export default meta;
export const Default: StoryObj<typeof meta> = {};
