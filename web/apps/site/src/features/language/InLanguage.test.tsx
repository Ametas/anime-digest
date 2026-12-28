import { commonResources, createI18n, useTranslation } from '@anime-hub/i18n';
import { render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it } from 'vitest';
import site from '../../../locales/ru/site.json';
import { InLanguage, useTagLabel } from '.';

function Page() {
  const { t } = useTranslation('site');
  const tag = useTagLabel();
  return <p>{t('nav.diary')} · {t('retry', { ns: 'common' })} · {tag({ key: 'isekai', ru: 'Исекай' })} · {tag({ key: 'new_tag', ru: 'Новый' })}</p>;
}

describe('InLanguage', () => {
  it('на языке профиля, русский сразу, при смене языка экран не пропадает', async () => {
    const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
    const page = (wanted?: string) => <I18nextProvider i18n={i18n}><InLanguage wanted={wanted}><Page /></InLanguage></I18nextProvider>;
    const { container, rerender } = render(page());
    expect(container).toHaveTextContent('Дневник · Повторить · Исекай · Новый');

    rerender(page('en'));
    expect(container).toHaveTextContent('Дневник');
    // тег, которого словарь ещё не знает, остаётся с названием из API
    expect(await screen.findByText('Diary · Try again · Isekai · Новый')).toBeInTheDocument();
    expect(document.documentElement.lang).toBe('en');
    expect(document.title).toBe('Neksa');

    rerender(page('ru'));
    expect(await screen.findByText(/^Дневник/)).toBeInTheDocument();
    expect(document.documentElement.lang).toBe('ru');
  });

  it('первый экран с другим языком ждёт словарь: русского текста не видно', async () => {
    const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
    const { container } = render(<I18nextProvider i18n={i18n}><InLanguage wanted="en"><Page /></InLanguage></I18nextProvider>);
    expect(container).toBeEmptyDOMElement();
    expect(await screen.findByText(/^Diary/)).toBeInTheDocument();
  });
});
