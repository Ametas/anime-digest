import { BellIcon, DiaryIcon, GlobeIcon, ProfileIcon, ShieldIcon, SunIcon } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import type { Section } from '../../features/settings';

export const SECTION_ICONS: Record<Section, ReactNode> = {
  account: <ProfileIcon />, notify: <BellIcon />, look: <SunIcon />, diary: <DiaryIcon />, lang: <GlobeIcon />, privacy: <ShieldIcon />,
};
