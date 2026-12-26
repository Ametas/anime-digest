import { DiaryIcon, FriendsIcon, HeartIcon, HomeIcon, ProfileIcon, ScheduleIcon, SearchIcon, SettingsIcon, SparkIcon, StatsIcon } from '@anime-hub/ui';
import { matchPath } from 'react-router';
import { useProfile } from '../features/session';

/** Разделы сайта: порядок и группы как в демо (главная · дневник, расписание, поиск, … · настройки). Одно место для панели и меню «Ещё». */
const GROUPS = [
  [{ to: '/', key: 'home', icon: <HomeIcon /> }],
  [
    { to: '/diary', key: 'diary', icon: <DiaryIcon /> },
    { to: '/schedule', key: 'schedule', icon: <ScheduleIcon /> },
    { to: '/search', key: 'search', icon: <SearchIcon /> },
    { to: '/identify', key: 'identify', icon: <SparkIcon /> },
    { to: '/recommendations', key: 'recommendations', icon: <HeartIcon /> },
    { to: '/stats', key: 'stats', icon: <StatsIcon /> },
    { to: '/friends', key: 'friends', icon: <FriendsIcon /> },
    { to: '/profile', key: 'profile', icon: <ProfileIcon /> },
  ],
  [{ to: '/settings', key: 'settings', icon: <SettingsIcon /> }],
] as const;

export type NavItem = (typeof GROUPS)[number][number];

/** На узком экране в нижней панели только эти разделы; остальные — в меню «Ещё». */
export const PRIMARY: ReadonlySet<string> = new Set(['home', 'diary', 'schedule', 'search']);

/** Группы разделов без выключенных функций. Что включено, говорит профиль: он уже загружен к первому кадру меню, поэтому пункты не появляются с опозданием. */
export function useNavGroups(): NavItem[][] {
  const features = useProfile().data?.features;
  return GROUPS.map((g) => g.filter((item) => (item.key !== 'identify' && item.key !== 'recommendations') || features?.[item.key]));
}

/** Открыт ли сейчас раздел из меню «Ещё» (тариф и админка тоже там): тогда на узком экране подсвечена кнопка «Ещё». */
export function isExtraPath(path: string): boolean {
  return ['/pro', '/admin', ...GROUPS.flat().filter((i) => !PRIMARY.has(i.key) && i.key !== 'settings').map((i) => i.to)]
    .some((to) => matchPath({ path: to, end: false }, path));
}
