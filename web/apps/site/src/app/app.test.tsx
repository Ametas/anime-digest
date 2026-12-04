import { commonResources, createI18n } from '@anime-hub/i18n';
import { render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { describe, expect, it } from 'vitest';
import site from '../../locales/ru/site.json';
import { routes } from './routes';

async function renderAt(path: string) {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(<I18nextProvider i18n={i18n}><RouterProvider router={router} /></I18nextProvider>);
  return router;
}

describe('маршруты сайта', () => {
  it('главная открывается лениво, заголовок из переводов', async () => {
    await renderAt('/');
    expect(await screen.findByRole('heading', { level: 1, name: 'Главная' })).toBeInTheDocument();
  });

  it('экраны-заглушки показывают своё название', async () => {
    await renderAt('/diary');
    expect(await screen.findByRole('heading', { level: 1, name: 'Дневник' })).toBeInTheDocument();
  });

  it('неизвестный адрес ведёт на главную', async () => {
    const router = await renderAt('/нет-такого');
    expect(await screen.findByRole('heading', { level: 1, name: 'Главная' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/');
  });
});
