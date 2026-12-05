import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { TelegramWidget } from './TelegramWidget';

describe('TelegramWidget', () => {
  it('вставляет скрипт Telegram в режиме data-auth-url с меткой входа', () => {
    const { container, unmount } = render(<TelegramWidget botUsername="hub_bot" state="tok-1" authUrl="/api/v1/auth/telegram/callback?state=tok-1" />);
    const script = container.querySelector('script');
    expect(script?.src).toBe('https://telegram.org/js/telegram-widget.js?22');
    expect(script?.dataset.telegramLogin).toBe('hub_bot');
    expect(script?.dataset.authUrl).toBe('/api/v1/auth/telegram/callback?state=tok-1');
    expect(script?.hasAttribute('data-onauth')).toBe(false);
    unmount();
    expect(container.querySelector('script')).toBeNull();
  });
});
