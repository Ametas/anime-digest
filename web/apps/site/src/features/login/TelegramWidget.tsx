import { telegramCallbackPath } from '@anime-hub/api/site';
import { useEffect, useRef } from 'react';

/** Скрипт виджета: единственный сторонний скрипт клиента, разрешён только CSP этой страницы. */
const WIDGET_SRC = 'https://telegram.org/js/telegram-widget.js?22';

interface Props {
  botUsername: string;
  state: string;
}

/**
 * Виджет Telegram Login. Режим `data-auth-url`: Telegram сам возвращает браузер на наш адрес с полями подписи.
 * Режим `data-onauth` не берём: он вызывает код через `eval`, а CSP без `unsafe-eval` его запретит.
 */
export function TelegramWidget({ botUsername, state }: Props) {
  const host = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const node = host.current;
    if (!node) return;
    const script = document.createElement('script');
    script.async = true;
    script.src = WIDGET_SRC;
    script.dataset.telegramLogin = botUsername;
    script.dataset.size = 'large';
    script.dataset.userpic = 'false';
    script.dataset.authUrl = telegramCallbackPath(state);
    node.append(script);
    return () => {
      node.replaceChildren();
    };
  }, [botUsername, state]);
  return <div ref={host} />;
}
