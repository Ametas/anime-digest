import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { hasBridge, listen, openBridge, post } from './bridge';
import { parseStart } from './start';

const PARAM = 'tgWebAppData';
/** Дольше вход не ждём: сайт откроется и сам скажет, что войти не вышло. */
const WAIT_MS = 10_000;

let inside = false;
let invite: string | null = null;

/** Сайт открыт миниаппом Telegram. */
export const inTelegram = () => inside;

/** Приглашение в друзья, по которому открыли приложение. Держим в памяти, а не в адресе: ссылкой на экран друзей делятся. */
export const pendingInvite = () => invite;
export const forgetInvite = () => { invite = null; };

/** Подписанные данные запуска из адреса; из адреса их сразу убираем, чтобы они не разошлись вместе со ссылкой. */
function takeLaunch(): string | null {
  const params = new URLSearchParams(window.location.hash.slice(1));
  const data = params.get(PARAM);
  if (data === null) return null;
  const url = new URL(window.location.href);
  url.hash = '';
  url.searchParams.delete('tgWebAppStartParam');
  window.history.replaceState(window.history.state, '', url);
  return data;
}

/** Цвета шапки и низа под фон сайта: иначе вокруг страницы остаётся рамка чужого цвета. */
function paint(): void {
  const color = getComputedStyle(document.documentElement).getPropertyValue('--bg').trim();
  const hex = /^#[0-9a-f]{3}$/i.test(color) ? `#${[...color.slice(1)].map((c) => c + c).join('')}` : color;
  if (!/^#[0-9a-f]{6}$/i.test(hex)) return;
  for (const part of ['header', 'background', 'bottom_bar']) post(`web_app_set_${part}_color`, { color: hex });
}

/** Тему сайт ставит атрибутами корня уже после запуска, и человек может её сменить. */
function followTheme(): void {
  paint();
  new MutationObserver(paint).observe(document.documentElement, { attributeFilter: ['data-look', 'data-season'] });
}

/** Отступы под жесты и вырезы, как их видит Telegram: в его окне `env(safe-area-inset-*)` бывает нулём. Верх закрывает его же шапка. */
function followInsets(): void {
  listen('safe_area_changed', (data) => {
    const insets = data as Partial<Record<'bottom' | 'left' | 'right', number>>;
    for (const side of ['bottom', 'left', 'right'] as const) {
      const value = Number(insets[side]);
      if (Number.isFinite(value) && value >= 0) document.documentElement.style.setProperty(`--tg-${side}`, `${value}px`);
    }
  });
  post('web_app_request_safe_area');
}

/** Ссылки наружу открывает сам Telegram: новая вкладка в его окне не работает. */
function followLinks(): void {
  document.addEventListener('click', (event) => {
    const link = event.target instanceof Element ? event.target.closest<HTMLAnchorElement>('a[target="_blank"]') : null;
    if (!link || event.defaultPrevented) return;
    event.preventDefault();
    const url = new URL(link.href);
    if (url.hostname === 't.me') post('web_app_open_tg_link', { path_full: url.pathname + url.search });
    else post('web_app_open_link', { url: url.href });
  });
}

/**
 * Запуск внутри Telegram: вход по подписанным данным и настройка окна. В обычном браузере ничего не делает, даже если в адресе есть чужие данные
 * запуска: иначе по подсунутой ссылке человек вошёл бы в чужой аккаунт.
 *
 * Возвращает метку ссылки, по которой открыли приложение, для аналитики.
 *
 * Входим при каждом запуске, не глядя на cookie: аккаунтов Telegram на телефоне бывает несколько, а cookie у них общие.
 */
export async function startInTelegram(): Promise<string | undefined> {
  const data = takeLaunch();
  if (!hasBridge() || (data === null && !remembered())) return undefined;
  inside = true;
  remember();
  openBridge();
  document.documentElement.dataset.telegram = '';
  // свайп вниз прокручивает наши шторки и списки; закрыть приложение можно за шапку
  post('web_app_setup_swipe_behavior', { allow_vertical_swipe: false });
  post('web_app_expand');
  followTheme();
  followInsets();
  followLinks();
  if (data === null) return 'miniapp';
  countLaunch();
  const { path, tag = 'miniapp', delivery, invite: code = null } = parseStart(new URLSearchParams(data).get('start_param'));
  if (path) window.history.replaceState(window.history.state, '', path);
  invite = code;
  await signIn(data);
  if (delivery) markOpened(delivery);
  return tag;
}

async function signIn(data: string): Promise<void> {
  try {
    await createSiteClient().POST('/v1/auth/telegram/miniapp', { body: { init_data: data }, signal: AbortSignal.timeout(WAIT_MS) });
  } catch (error) {
    // сессии может и не быть: тогда экран предложит открыть приложение заново
    console.warn('miniapp sign-in failed', error instanceof ApiError ? error.extra : error);
  }
}

/** Открыли из уведомления о серии: напоминать о нём больше не нужно. Запуск этого не ждёт. */
function markOpened(id: number): void {
  createSiteClient().POST('/v1/me/notify/deliveries/{id}/ack', { params: { path: { id } }, body: { action: 'open' } }).catch(() => {});
}

/** Приложение нарисовано: Telegram убирает заставку. */
export function showInTelegram(): void {
  if (inside) post('web_app_ready');
}

export function closeInTelegram(): void {
  post('web_app_close');
}

const KEY = 'miniapp';

/** Обновление страницы внутри Telegram теряет данные запуска из адреса; помним только сам факт, не данные. */
function remember(): void {
  try {
    sessionStorage.setItem(KEY, '1');
  } catch {
    // без хранилища после обновления сайт откроется как обычный
  }
}

function remembered(): boolean {
  try {
    return sessionStorage.getItem(KEY) !== null;
  } catch {
    return false;
  }
}

const LAUNCHES = 'miniapp-launches';

/** Сколько раз открывали миниапп на этом устройстве. */
export function launches(): number {
  try {
    return Number(localStorage.getItem(LAUNCHES)) || 0;
  } catch {
    return 0;
  }
}

function countLaunch(): void {
  try {
    localStorage.setItem(LAUNCHES, String(launches() + 1));
  } catch {
    // без хранилища ярлык просто не предложим
  }
}

/** Для тестов. */
export function resetTelegram(): void {
  inside = false;
  invite = null;
}
