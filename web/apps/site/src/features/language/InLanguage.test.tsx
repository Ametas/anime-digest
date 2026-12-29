import { commonResources, createI18n, useTranslation } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { afterEach, describe, expect, it } from 'vitest';
import site from '../../../locales/ru/site.json';
import { addressLanguage, InLanguage, useTagLabel, withoutLanguage } from '.';
import { twinAddress } from './address';

function Page() {
  const { t } = useTranslation('site');
  const tag = useTagLabel();
  return <p>{t('nav.diary')} · {t('retry', { ns: 'common' })} · {tag({ key: 'isekai', ru: 'Исекай' })} · {tag({ key: 'new_tag', ru: 'Новый' })}</p>;
}

describe('InLanguage', () => {
  it('на языке профиля, русский сразу, при смене языка экран не пропадает', async () => {
    const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
    const client = new QueryClient();
    client.setQueryData(['shelves'], 'русские жанры');
    const page = (wanted?: string) => <I18nextProvider i18n={i18n}><QueryClientProvider client={client}><InLanguage wanted={wanted}><Page /></InLanguage></QueryClientProvider></I18nextProvider>;
    const { container, rerender } = render(page());
    expect(container).toHaveTextContent('Дневник · Повторить · Исекай · Новый');

    rerender(page('en'));
    expect(container).toHaveTextContent('Дневник');
    // тег, которого словарь ещё не знает, остаётся с названием из API
    expect(await screen.findByText('Diary · Try again · Isekai · Новый')).toBeInTheDocument();
    expect(document.documentElement.lang).toBe('en');
    expect(client.getQueryState(['shelves'])?.isInvalidated, 'загруженное по-русски перечитываем').toBe(true);
    expect(document.title).toBe('Neksa');

    rerender(page('ru'));
    expect(await screen.findByText(/^Дневник/)).toBeInTheDocument();
    expect(document.documentElement.lang).toBe('ru');
  });

  it('первый экран с другим языком ждёт словарь: русского текста не видно', async () => {
    const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
    const { container } = render(<I18nextProvider i18n={i18n}><QueryClientProvider client={new QueryClient()}><InLanguage wanted="en"><Page /></InLanguage></QueryClientProvider></I18nextProvider>);
    expect(container).toBeEmptyDOMElement();
    expect(await screen.findByText(/^Diary/)).toBeInTheDocument();
  });
});

describe('адреса языков', () => {
  afterEach(() => window.history.replaceState(null, '', '/'));

  it('английский — только целая приставка /en', () => {
    expect(['/en', '/en/', '/en/anime/7', '/', '/english', '/anime/en'].map(addressLanguage)).toEqual(['en', 'en', 'en', 'ru', 'ru', 'ru']);
    expect(['/en', '/en/anime/7', '/anime'].map(withoutLanguage)).toEqual(['/', '/anime/7', '/anime']);
  });

  it('у страницы есть пара на другом языке, условия в адресе остаются', () => {
    const origin = window.location.origin;
    expect(twinAddress('/anime', '?genres=drama')).toEqual({ language: 'en', href: `${origin}/en/anime?genres=drama` });
    expect(twinAddress('/', '').href).toBe(`${origin}/en`);
    window.history.replaceState(null, '', '/en/anime');
    expect(twinAddress('/anime', '')).toEqual({ language: 'ru', href: `${origin}/anime` });
  });
});
