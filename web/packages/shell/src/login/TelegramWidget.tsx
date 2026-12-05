import { useEffect, useRef } from 'react';

/** Скрипт виджета: единственный сторонний скрипт клиента, разрешён только CSP этой страницы. */
const WIDGET_SRC = 'https://telegram.org/js/telegram-widget.js?22';

interface Props {
  botUsername: string;
  /** Метка входа: нужна, чтобы пересобрать виджет, когда она сменилась. */
  state: string;
  /** Куда Telegram вернёт браузер с подписанными полями (`data-auth-url`): у сайта и у админки он свой. */
  authUrl: string;
}

/**
 * Виджет Telegram Login. Режим `data-auth-url`: Telegram сам возвращает браузер на наш адрес с полями подписи.
 * Режим `data-onauth` не берём: он вызывает код через `eval`, а CSP без `unsafe-eval` его запретит.
 */
export function TelegramWidget({ botUsername, state, authUrl }: Props) {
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
    script.dataset.authUrl = authUrl;
    node.append(script);
    return () => {
      node.replaceChildren();
    };
  }, [botUsername, state, authUrl]);
  return <div ref={host} />;
}
