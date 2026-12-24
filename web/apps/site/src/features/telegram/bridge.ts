/**
 * Связь с приложением Telegram (https://core.telegram.org/api/web-events). Своя вместо `telegram-web-app.js`: сторонние скрипты на сайте запрещены,
 * а нужна от него малая часть. Отвечает только за доставку событий туда и обратно.
 */
type Listener = (data: unknown) => void;

interface Host {
  TelegramWebviewProxy?: { postEvent: (type: string, data: string) => void };
  external?: { notify?: (message: string) => void };
}

const host = () => window as unknown as Host;
const listeners = new Map<string, Set<Listener>>();

/** Открыт ли сайт внутри приложения Telegram: там есть, куда слать события. Веб-версия открывает миниапп в чужом фрейме, а его запрещает CSP. */
export function hasBridge(): boolean {
  const { TelegramWebviewProxy: proxy, external } = host();
  return typeof proxy?.postEvent === 'function' || typeof external?.notify === 'function';
}

export function post(type: string, data: object | '' = ''): void {
  const { TelegramWebviewProxy: proxy, external } = host();
  if (typeof proxy?.postEvent === 'function') proxy.postEvent(type, JSON.stringify(data));
  else external?.notify?.(JSON.stringify({ eventType: type, eventData: data }));
}

export function listen(type: string, listener: Listener): () => void {
  const known = listeners.get(type) ?? new Set();
  listeners.set(type, known.add(listener));
  return () => { known.delete(listener); };
}

function receive(type: string, data: unknown): void {
  listeners.get(type)?.forEach((listener) => listener(data));
}

/** Приложения разных систем зовут одну и ту же функцию под разными именами. */
export function openBridge(): void {
  Object.assign(window, {
    TelegramGameProxy_receiveEvent: receive,
    TelegramGameProxy: { receiveEvent: receive },
    Telegram: { WebView: { receiveEvent: receive } },
  });
}
