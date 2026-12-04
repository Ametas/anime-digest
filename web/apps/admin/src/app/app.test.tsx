import { commonResources, createI18n } from '@anime-hub/i18n';
import { render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { describe, expect, it } from 'vitest';
import admin from '../../locales/ru/admin.json';
import { routes } from './routes';

describe('маршруты админки', () => {
  it('обзор открывается лениво', async () => {
    const i18n = await createI18n({ ru: { ...commonResources.ru, admin } });
    const router = createMemoryRouter(routes, { initialEntries: ['/'] });
    render(<I18nextProvider i18n={i18n}><RouterProvider router={router} /></I18nextProvider>);
    expect(await screen.findByRole('heading', { level: 1, name: 'Обзор' })).toBeInTheDocument();
  });
});
