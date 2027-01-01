import i18next, { type i18n, type Resource } from 'i18next';
import { initReactI18next } from 'react-i18next';
import common from '../locales/ru/common.json';

export { useTranslation, Trans } from 'react-i18next';
export { useFormat } from './format';

/** Языки, которые знает клиент. Добавить язык = добавить каталог `locales/<язык>` и строку здесь. */
export const LANGUAGES = ['ru', 'en'] as const;
export type Language = (typeof LANGUAGES)[number];
export const DEFAULT_LANGUAGE: Language = 'ru';

/** Общие переводы пакета; приложение добавляет свои пространства имён. Остальные языки сайт догружает сам, когда они выбраны. */
export const commonResources = { ru: { common } } satisfies Resource;

/** Язык из настройки пользователя; незнакомый или не заданный — русский. Язык браузера здесь не спрашиваем: гостю сайта его выбирает `features/language`, админка русская. */
export function pickLanguage(preferred: string | null | undefined): Language {
  return LANGUAGES.find((l) => preferred?.toLowerCase().startsWith(l)) ?? DEFAULT_LANGUAGE;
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
