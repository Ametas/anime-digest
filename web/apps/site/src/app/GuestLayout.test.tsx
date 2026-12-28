import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter, Route, Routes } from 'react-router';
import { afterEach, expect, it, vi } from 'vitest';
import site from '../../locales/ru/site.json';
import { GuestLayout } from './GuestLayout';

vi.mock('../features/backdrop', () => ({ Backdrop: ({ reading }: { reading: boolean }) => <i data-testid="backdrop" data-reading={reading} /> }));
afterEach(() => vi.unstubAllGlobals());

it('фон один на все страницы гостя: при переходе с главной он не создаётся заново', async () => {
  vi.stubGlobal('fetch', async () => new Response('{"status":404}', { status: 404, headers: { 'content-type': 'application/problem+json' } }));
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient()}>
        <UiProvider>
          <MemoryRouter>
            <Routes><Route element={<GuestLayout />}><Route path="/" element="главная" /><Route path="/anime/schedule" element="расписание" /></Route></Routes>
          </MemoryRouter>
        </UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  const backdrop = await screen.findByTestId('backdrop');
  expect(backdrop).toHaveAttribute('data-reading', 'true');
  await userEvent.click(screen.getByRole('link', { name: 'Расписание' }));
  expect(await screen.findByText('расписание')).toBeInTheDocument();
  expect(screen.getByTestId('backdrop')).toBe(backdrop);
  expect(backdrop).toHaveAttribute('data-reading', 'false');
});
