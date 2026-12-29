import type { Language } from '@anime-hub/i18n';
import type { Resource } from 'i18next';

/** Английские открытые страницы живут под этой приставкой. Она же — `basename` маршрутизатора: внутри сайта адреса пишем без неё. */
const ENGLISH = '/en';

/** Язык адреса: его читает гость. У вошедшего язык — из профиля. */
export const addressLanguage = (path = window.location.pathname): Language => (/^\/en(\/|$)/.test(path) ? 'en' : 'ru');

/** Тот же адрес без приставки языка. */
export const withoutLanguage = (path: string) => path.replace(/^\/en(?=\/|$)/, '') || '/';

/** С чем запускать страницу на языке `language`. Английские тексты догружаются до первого экрана; не загрузились — страница откроется русской. */
export async function startIn(language: Language, russian: Resource): Promise<{ resources: Resource; language: Language }> {
  if (language !== 'en') return { resources: russian, language: 'ru' };
  try {
    const { english } = await import('./english');
    return { resources: { ...russian, en: english }, language };
  } catch (e) {
    console.warn('language', e);
    return { resources: russian, language: 'ru' };
  }
}

/** Приставка для маршрутизатора; у русских страниц её нет. */
export const addressBase = () => (addressLanguage() === 'en' ? ENGLISH : undefined);

/** Адрес этой же страницы на другом языке; `path` — внутренний, без приставки. Полный, с доменом: так ссылка выходит из-под `basename`. */
export function twinAddress(path: string, search: string): { language: Language; href: string } {
  const language = addressLanguage() === 'en' ? 'ru' : 'en';
  return { language, href: `${window.location.origin}${language === 'en' ? `${ENGLISH}${path === '/' ? '' : path}` : path}${search}` };
}
