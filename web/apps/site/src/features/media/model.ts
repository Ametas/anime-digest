import type { components } from '@anime-hub/api/site';

/** Раздел: аниме или манга (манга, манхва, маньхуа, ранобэ). */
export type Media = components['schemas']['MediaType'];
export const MEDIA: readonly Media[] = ['anime', 'manga'];

/** Параметр адреса с разделом; аниме — по умолчанию и в адресе не пишется. */
export const MEDIA_PARAM = 'media';

/** Вариант текста для раздела (`context` у i18next): у манги «Читаю» и «глава», у аниме — обычные ключи. Нет варианта — берётся обычный текст. */
export const wordsFor = (media: Media) => (media === 'manga' ? 'manga' : undefined);

/** Раздел тайтла: главы и тома API отдаёт только у манги. */
export const mediaOf = (title: { manga?: object | null }): Media => (title.manga ? 'manga' : 'anime');

/** Раздел для запроса: аниме не пишем, это значение по умолчанию. */
export const mediaQuery = (media: Media) => (media === 'manga' ? media : undefined);

/** Адрес экрана с тем же разделом. */
export const withMedia = (path: string, media: Media) => (media === 'manga' ? `${path}?${MEDIA_PARAM}=manga` : path);
