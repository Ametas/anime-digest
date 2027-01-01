import { preload } from '../preload';

/** Роутер и меню используют одни импорты. Загрузка модуля не запускает запросы страницы. */
export const pages = {
  '/': async () => ({ Component: (await import('../pages/home')).HomePage }),
  '/diary': async () => ({ Component: (await import('../pages/diary')).DiaryPage }),
  '/schedule': async () => ({ Component: (await import('../pages/schedule')).SchedulePage }),
  '/identify': async () => ({ Component: (await import('../pages/identify')).IdentifyPage }),
  '/recommendations': async () => ({ Component: (await import('../pages/recommendations')).RecommendationsPage }),
  '/anime': async () => ({ Component: (await import('../pages/catalog')).CatalogPage }),
  '/anime/schedule': async () => ({ Component: (await import('../pages/week')).WeekPage }),
  '/anime/:ref': async () => ({ Component: (await import('../pages/title')).TitlePage }),
  '/manga/:ref': async () => ({ Component: (await import('../pages/title')).TitlePage }),
  '/character/:ref': async () => ({ Component: (await import('../pages/character')).CharacterPage }),
  '/search': async () => ({ Component: (await import('../pages/search')).SearchPage }),
  '/stats': async () => ({ Component: (await import('../pages/stats')).StatsPage }),
  '/profile': async () => ({ Component: (await import('../pages/profile')).ProfilePage }),
  '/friends': async () => ({ Component: (await import('../pages/friends')).FriendsPage }),
  '/privacy': async () => ({ Component: (await import('../pages/privacy')).PrivacyPage }),
  '/sources': async () => ({ Component: (await import('../pages/sources')).SourcesPage }),
  '/pro': async () => ({ Component: (await import('../pages/pro')).ProPage }),
};

export function preloadPage(path: keyof typeof pages) {
  preload(pages[path]);
}
