import { useTranslation } from '@anime-hub/i18n';
import { Badge, Tabs, TabsContent, TabsList, TabsTrigger } from '@anime-hub/ui';
import { type ReactNode, useId, useState } from 'react';
import { type Media, MediaSwitch } from '../media';
import { ActivityBlock } from './ActivityBlock';
import { FavoritesBlock } from './FavoritesBlock';
import type { Profile, ProfileBlock } from './hooks';
import { ProfileHero } from './ProfileHero';
import { SideBlock } from './SideBlock';
import { WatchingBlock } from './WatchingBlock';
import styles from './Profile.module.css';

type Shelf = NonNullable<Profile['achievements']>;
/** Места под содержимое других фич: страница собирает, профиль их не импортирует. Нет данных или слота — ничего не рисуется. */
export interface ProfileSlots {
  /** На обзоре есть переход к полке, во вкладке показывается всё полученное из ответа профиля. */
  achievements?: (shelf: Shelf, self: boolean, onMore?: () => void) => ReactNode;
  pinned?: (shelf: Shelf, self: boolean) => ReactNode;
}

interface Props {
  profile: Profile;
  media: Media;
  hidden?: ReadonlySet<ProfileBlock>;
  actions?: ReactNode;
  slots?: ProfileSlots;
  preview?: boolean;
  /** На экране ещё прежний раздел, новый загружается. */
  busy?: boolean;
}

/** Профиль друга уже отфильтрован API. Предпросмотр у владельца лишь убирает выключенные им блоки. */
export function ProfileView({ profile: p, media, hidden, actions, slots, preview, busy }: Props) {
  const { t } = useTranslation('site');
  const [selected, select] = useState('overview');
  const listId = useId();
  const mark = (b: ProfileBlock) => hidden?.has(b) && !preview ? <Badge tone="off">{t('profile.hiddenFromFriends')}</Badge> : undefined;
  const shelf = slots?.achievements && p.achievements;
  const watching = p.watching.length > 0;
  const favorites = p.favorites.length > 0;
  const activity = p.activity.length > 0;
  const tabs = ['overview'];
  if (favorites) tabs.push('favorites');
  if (activity) tabs.push('activity');
  if (shelf) tabs.push('achievements');
  const value = tabs.includes(selected) ? selected : 'overview';
  const show = (tab: string) => {
    select(tab);
    document.getElementById(listId)?.querySelector<HTMLElement>(`[data-tab="${tab}"]`)?.focus();
  };
  const awards = (onMore?: () => void) => shelf && slots?.achievements?.(shelf, p.is_self && !preview, onMore);
  return (
    <div className={styles.root}>
      <div className={styles.page} aria-busy={busy || undefined}>
        <ProfileHero profile={p} media={media} actions={actions} preview={preview}
          statsHidden={!preview && hidden?.has('stats')} pinned={p.achievements && !preview && slots?.pinned?.(p.achievements, p.is_self)} />
        {preview && <p className={styles.note}>{t('profile.previewHint')}</p>}
        {p.access === 'none' && <p className={styles.closed}>{t('profile.closed')}</p>}
        <Tabs value={value} onValueChange={select}>
          {p.access !== 'none' && (
            <div className={styles.toolbar}>
              <TabsList id={listId} className={styles.tabs} bare aria-label={t('profile.sections')}>
                {tabs.map((tab) => <TabsTrigger key={tab} data-tab={tab} value={tab}>{t(`profile.tabs.${tab}`)}</TabsTrigger>)}
              </TabsList>
              <MediaSwitch inline />
            </div>
          )}
          <TabsContent value="overview" className={styles.cols}>
            {watching && <div className={styles.watching}><WatchingBlock self={p.is_self && !preview} items={p.watching} aside={mark('watching')} /></div>}
            {favorites && <div className={styles.favorites}><FavoritesBlock items={p.favorites} aside={mark('favorites')} onMore={() => show('favorites')} /></div>}
            {(shelf || p.genres.length > 0 || !p.is_self) && (
              <div className={styles.aside}>
                <SideBlock profile={p} genresAside={mark('genres')}
                  top={shelf && <>{mark('achievements')}{awards(() => show('achievements'))}</>} />
              </div>
            )}
          </TabsContent>
          {favorites && <TabsContent value="favorites"><FavoritesBlock items={p.favorites} aside={mark('favorites')} /></TabsContent>}
          {activity && <TabsContent value="activity"><ActivityBlock items={p.activity} aside={mark('activity')} /></TabsContent>}
          {shelf && <TabsContent value="achievements">{mark('achievements')}{awards()}</TabsContent>}
        </Tabs>
      </div>
    </div>
  );
}
