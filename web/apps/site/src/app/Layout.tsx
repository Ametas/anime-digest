import { SpeechWarmup } from '../features/speech';
import { resetRise, useEnterAnimation } from '@anime-hub/ui';
import { useState } from 'react';
import { matchPath, Outlet, useLocation } from 'react-router';
import { TitleSheetHost } from '../features/diary';
import { SiteFooter, SOURCES_PAGE } from '../features/docs';
import { LookEffects } from '../features/look';
import { SessionGate } from '../features/session';
import { ShortcutOffer, useBackButton } from '../features/telegram';
import { PRIVACY_PAGE, useVisits, VisitNotice } from '../features/visits';
import styles from './Layout.module.css';
import { GuestLayout } from './GuestLayout';
import { ImportHost } from './ImportHost';
import { MoreMenu } from './MoreMenu';
import { Rail } from './Rail';
import { SettingsHost } from './SettingsHost';

/** Экраны, открытые без входа: гость видит их в упрощённом каркасе (`GuestLayout`), а не уходит на страницу входа. На `/` гостю — лендинг. */
const OPEN_PATHS = ['/', '/anime', '/manga', '/:media/:kind/:slug', '/anime/:ref', '/manga/:ref', '/character/:ref', PRIVACY_PAGE, SOURCES_PAGE];

/** Каркас всех экранов за сессией: капсула навигации и экран. Выход и имя — в настройках. Открытые экраны гость видит без них. */
export function Layout() {
  const path = useLocation().pathname;
  const [seen, setSeen] = useState<string | null>(null);
  // очередь появления блоков нового экрана начинается с нуля до того, как они смонтируются
  if (seen !== path) {
    setSeen(path);
    resetRise();
  }
  useEnterAnimation(path);
  useVisits(path);
  useBackButton();
  const open = OPEN_PATHS.some((p) => matchPath(p, path));
  return (
    <>
      <SessionGate guest={open ? <GuestLayout /> : undefined}>
        <SpeechWarmup />
        <LookEffects />
        <Rail />
        <TitleSheetHost />
        <SettingsHost />
        <ImportHost />
        <MoreMenu />
        <ShortcutOffer />
        <div className={styles.main}>
          <div className={styles.wrap}>
            <Outlet />
            <SiteFooter />
          </div>
        </div>
      </SessionGate>
      {/* на самой странице о конфиденциальности ответ даёт переключатель */}
      {path !== PRIVACY_PAGE && <VisitNotice />}
    </>
  );
}
