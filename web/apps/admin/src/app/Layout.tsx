import { resetRise, useAmbient, useEnterAnimation, useMedia } from '@anime-hub/ui';
import { useCallback, useState } from 'react';
import { Outlet, useLocation } from 'react-router';
import { AdminGate } from '../features/session';
import { useCounts } from '../features/today';
import { isEmbedded } from '../embedded';
import { ADMIN_BUNDLE_MARKER } from '../marker';
import { placeOf } from '../shared/sections';
import { Finder, useFindKey } from './Finder';
import styles from './Layout.module.css';
import { SideMenu, TopMenu } from './Menu';

/** Часы декора (круги у живых точек, блик полос). Внутри сайта их уже ведёт он сам, вторые удвоили бы скорость. */
function Ambient() {
  useAmbient();
  return null;
}

function Shell() {
  const { pathname } = useLocation();
  const [seen, setSeen] = useState<string | null>(null);
  // очередь появления блоков нового экрана начинается с нуля до того, как они смонтируются
  if (seen !== pathname) { setSeen(pathname); resetRise(); }
  useEnterAnimation(pathname);
  const narrow = useMedia('(max-width: 60rem)');
  const counts = useCounts();
  const place = placeOf(pathname);
  const [finding, setFinding] = useState(false);
  const find = useCallback(() => setFinding(true), []);
  useFindKey(find);
  const Menu = narrow ? TopMenu : SideMenu;
  return (
    <div className={styles.wrap}>
      <Menu place={place} counts={counts} onFind={find} />
      <Outlet />
      <Finder open={finding} onOpenChange={setFinding} />
      {!isEmbedded() && <Ambient />}
    </div>
  );
}

/** Каркас всех экранов за админской сессией: меню разделов, поиск и сам экран. Метка бандла нужна `bundle-guard`. */
export function Layout() {
  return (
    <div className={isEmbedded() ? `${styles.main} ${styles.embedded}` : styles.main} data-bundle={ADMIN_BUNDLE_MARKER}>
      <AdminGate><Shell /></AdminGate>
    </div>
  );
}
