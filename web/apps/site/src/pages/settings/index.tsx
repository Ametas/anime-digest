import { useLayoutEffect, useRef } from 'react';
import { useSettingsPlace } from '../../features/settings';
import { PlaceContent } from './PlaceContent';
import { SettingsHome } from './SettingsHome';
import { SettingsNav } from './SettingsNav';
import styles from './Settings.module.css';

/**
 * Содержимое шторки настроек (`app/SettingsHost`), отдельного экрана нет. На телефоне — список разделов, каждый открывается своим экраном;
 * на широкой шторке список стоит слева, раздел рядом.
 */
export function SettingsPanels() {
  const { place, wide } = useSettingsPlace();
  const top = useRef<HTMLDivElement>(null);
  // новый раздел начинается с начала, а не с того места, где прокрутили прошлый
  useLayoutEffect(() => { top.current?.scrollIntoView?.({ block: 'start', behavior: 'instant' }); }, [place]);
  return (
    <div ref={top} className={wide ? styles.wide : styles.narrow}>
      {wide && <SettingsNav />}
      {place === 'root' ? <SettingsHome /> : <PlaceContent key={place} place={place} />}
    </div>
  );
}
