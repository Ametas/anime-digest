import { commonResources, createI18n } from '@anime-hub/i18n';
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import login from '../../locales/ru/login.json';
import { LoginPage } from './LoginPage';

describe('страница входа администратора', () => {
  it('показывает заголовок из переводов', async () => {
    const i18n = await createI18n({ ru: { ...commonResources.ru, login } });
    render(<LoginPage i18n={i18n} />);
    expect(screen.getByRole('heading', { level: 1, name: 'Вход администратора' })).toBeInTheDocument();
  });
});
