import i18next, { type i18n, type Resource } from 'i18next';
import { initReactI18next } from 'react-i18next';
import common from '../locales/ru/common.json';

export { useTranslation, Trans } from 'react-i18next';
export { useFormat } from './format';

/** Языки, которые знает клиент. Добавить язык = добавить каталог `locales/<язык>` и строку здесь. */
export const LANGUAGES = ['ru'] as const;
export type Language = (typeof LANGUAGES)[number];
export const DEFAULT_LANGUAGE: Language = 'ru';

/** Общие переводы пакета; приложение добавляет свои пространства имён. */
export const commonResources = { ru: { common } } satisfies Resource;

/** Выбор языка: настройка пользователя из API, затем язык браузера, затем русский. */
export function pickLanguage(preferred: string | undefined, browser: readonly string[] = []): Language {
  const known = (code: string | undefined) => LANGUAGES.find((l) => code?.toLowerCase().startsWith(l));
  return known(preferred) ?? browser.map(known).find(Boolean) ?? DEFAULT_LANGUAGE;
}

/** Создаёт отдельный экземпляр i18next приложения: `apps` складывают свои ресурсы поверх `commonResources`. */
export async function createI18n(resources: Resource, language: Language = DEFAULT_LANGUAGE): Promise<i18n> {
  const instance = i18next.createInstance();
  await instance.use(initReactI18next).init({
    resources,
    lng: language,
    fallbackLng: DEFAULT_LANGUAGE,
    defaultNS: 'common',
    interpolation: { escapeValue: false },
    returnNull: false,
  });
  return instance;
}

/** Запуск в браузере: язык браузера (настройку пользователя приложение подставит позже), затем русский. */
export function bootI18n(resources: Resource): Promise<i18n> {
  return createI18n(resources, pickLanguage(undefined, navigator.languages));
}
