import type { Language } from '@anime-hub/i18n';
import { addressLanguage, twinAddress, withoutLanguage } from './address';

const CHOICE = 'language';
const MOVED = 'language-moved';

/** Метка ссылки «EN»/«RU»: человек выбрал язык сам. В адресе, а не в обработчике клика: так выбор виден и при открытии в новой вкладке. */
export const CHOSEN = '#chosen-language';

/**
 * Роботы: им язык не переключаем. Google запускает скрипты с английским браузером и вместо русских страниц увидел бы только английские.
 * Список — как у учёта посещений (`api/src/services/visits/client.rs`), но он свой: здесь лишнее совпадение безвредно.
 */
const ROBOT = /bot|crawl|spider|slurp|inspectiontool|googleother|google-read|headless|lighthouse|preview|facebookexternalhit|whatsapp/i;

/** Где по-русски читают и те, у кого браузер на другом языке. */
const RUSSIAN_READERS = new Set(['ru', 'be', 'uk', 'kk', 'ky', 'uz', 'tg', 'tk', 'hy', 'az', 'ka']);

/**
 * Часовые пояса тех же стран. Пояс берётся из системы, и VPN его не меняет: человек из Москвы с английским Windows остаётся на русском сайте.
 * `UTC` пишут браузеры, которые прячут настоящий пояс (Tor): о таком человеке ничего не известно.
 */
const RUSSIAN_ZONES = new Set([
  ...['Moscow', 'Kaliningrad', 'Samara', 'Saratov', 'Ulyanovsk', 'Volgograd', 'Astrakhan', 'Kirov', 'Simferopol', 'Minsk', 'Kyiv', 'Kiev', 'Chisinau'].map((city) => `Europe/${city}`),
  ...['Yekaterinburg', 'Omsk', 'Novosibirsk', 'Barnaul', 'Tomsk', 'Novokuznetsk', 'Krasnoyarsk', 'Irkutsk', 'Chita', 'Yakutsk', 'Khandyga', 'Vladivostok', 'Ust-Nera', 'Magadan',
    'Sakhalin', 'Srednekolymsk', 'Kamchatka', 'Anadyr', 'Almaty', 'Qyzylorda', 'Qostanay', 'Aqtobe', 'Aqtau', 'Atyrau', 'Oral', 'Bishkek', 'Tashkent', 'Samarkand', 'Dushanbe',
    'Ashgabat', 'Yerevan', 'Baku', 'Tbilisi'].map((city) => `Asia/${city}`),
  'UTC', 'Etc/UTC', 'Etc/GMT', 'GMT',
]);

/** Запоминает выбор по метке ссылки и убирает её из адреса. Вызывается до запуска приложения, пока адрес не тронул маршрутизатор. */
export function readChoice(): void {
  if (window.location.hash !== CHOSEN) return;
  window.history.replaceState(window.history.state, '', window.location.pathname + window.location.search);
  try {
    localStorage.setItem(CHOICE, addressLanguage());
  } catch {
    // без хранилища язык сам не переключается (`wantedLanguage`), выбор и так остаётся в адресе
  }
}

/**
 * На каком языке показать сайт гостю: его выбор, иначе язык браузера. `null` — не знаем, остаётся язык адреса. Страну не спрашиваем: с VPN она чужая.
 * Решает браузер, а не сервер: ответ по адресу у всех один, и общий кеш (CDN) не отдаст страницу на чужом языке.
 */
export function wantedLanguage(): Language | null {
  if (navigator.webdriver || ROBOT.test(navigator.userAgent)) return null;
  try {
    const chosen = localStorage.getItem(CHOICE);
    if (chosen === 'ru' || chosen === 'en') return chosen;
  } catch {
    // выбор человека здесь не запомнить: сами переключали бы язык обратно при каждом открытии
    return null;
  }
  const codes = (navigator.languages ?? []).map((tag) => tag.toLowerCase().split('-')[0] ?? '');
  if (codes.length === 0) return null;
  if (codes[0] === 'ru') return 'ru';
  if (codes.some((code) => RUSSIAN_READERS.has(code))) return null;
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  return !zone || RUSSIAN_ZONES.has(zone) ? null : 'en';
}

/** Открывает эту же страницу по адресу другого языка; «назад» на прежнюю не возвращает. */
export function moveToTwin(): void {
  const { pathname, search, hash } = window.location;
  try {
    sessionStorage.setItem(MOVED, '1');
  } catch {
    // без хранилища учёт посчитает страницу дважды
  }
  window.location.replace(twinAddress(withoutLanguage(pathname), search).href + hash);
}

/** Страницу открыл `moveToTwin`, а не человек: посещение уже посчитано. Спрашивают один раз. */
export function takeMove(): boolean {
  try {
    const moved = sessionStorage.getItem(MOVED) !== null;
    sessionStorage.removeItem(MOVED);
    return moved;
  } catch {
    return false;
  }
}
