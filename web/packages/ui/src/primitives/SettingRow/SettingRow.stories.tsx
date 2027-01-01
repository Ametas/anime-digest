import type { Meta, StoryObj } from '@storybook/react-vite';
import { BellIcon } from '../../icons';
import { Switch } from '../Switch';
import { SettingGroup } from './SettingGroup';
import { SettingRow } from './SettingRow';

const meta = { title: 'SettingRow', component: SettingRow, args: { title: 'По франшизам', hint: 'Сезоны одной франшизы — одной строкой в списке.', children: <Switch aria-label="По франшизам" defaultChecked /> } } satisfies Meta<typeof SettingRow>;
export default meta;
export const Default: StoryObj<typeof meta> = {};

/** Карточка со строками: переключатель, переход со значением и опасное действие. */
export const Group: StoryObj<typeof meta> = {
  render: () => (
    <SettingGroup title="Новые серии" note="По времени Europe/Moscow.">
      <SettingRow title="Уведомления" hint="Присылает бот дневника"><Switch aria-label="Уведомления" defaultChecked /></SettingRow>
      <SettingRow icon={<BellIcon />} title="Подписки" value="2 из 3" onOpen={() => {}} />
      <SettingRow title="Выйти на всех устройствах" tone="danger" onRun={() => {}} />
    </SettingGroup>
  ),
};

export const Warning: StoryObj<typeof meta> = { render: () => <SettingGroup tone="warn"><SettingRow title="Уведомления не придут" hint="Откройте бота дневника." /></SettingGroup> };
