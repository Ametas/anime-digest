import { ApiError } from '@anime-hub/api/site';
import { commonResources, createI18n } from '@anime-hub/i18n';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { PageError } from './PageError';

const api = (status: number) => new ApiError(status, 'x', undefined, undefined);

async function show(error: unknown) {
  const onRetry = vi.fn();
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(<I18nextProvider i18n={i18n}><PageError error={error} missing={{ title: 'Такого тайтла нет', hint: 'Ищите' }} onRetry={onRetry} /></I18nextProvider>);
  return onRetry;
}

describe('страница не загрузилась', () => {
  it('«такого нет» — только когда это сказал сервер', async () => {
    await show(api(404));
    expect(screen.getByText('Такого тайтла нет')).toBeInTheDocument();
    expect(screen.queryByRole('button')).toBeNull();
  });

  it.each([
    [api(429), 'Слишком много запросов'],
    [api(503), 'Страница не загрузилась'],
    [new TypeError('Failed to fetch'), 'Страница не загрузилась'],
  ])('%s — причина и повтор', async (error, title) => {
    const onRetry = await show(error);
    expect(screen.getByText(title)).toBeInTheDocument();
    expect(screen.queryByText('Такого тайтла нет')).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Повторить' }));
    expect(onRetry).toHaveBeenCalledOnce();
  });
});
