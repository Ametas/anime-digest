import type { components } from '@anime-hub/api/site';
import { commonResources, createI18n } from '@anime-hub/i18n';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { ReadOn } from './ReadOn';

type Source = components['schemas']['AnimeSource'];
type Coverage = NonNullable<Source['coverage']>;

const url = 'https://www.mangaupdates.com/series/abc';
const coverage: Coverage = { from: 61, to: 80, volume: 9, next: 81, total: 160, differs: false, url };
const source = (over: Partial<Coverage> | null): Source => ({
  title: { id: 300, name: 'Фрирен', name_orig: 'Sousou no Frieren', slug: 'sousou-no-frieren', kind: 'manga', year: 2020, release_status: 'ongoing', episodes_aired: 0, episodes_total: null, score: null, poster_url: null, sources: [], franchise_id: null, manga: { chapters_total: null, volumes_total: null } },
  in_diary: true,
  coverage: over && { ...coverage, ...over },
});

async function show(sources: Source[], onOpen?: (id: number) => void) {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(<I18nextProvider i18n={i18n}><MemoryRouter><ReadOn sources={sources} onOpen={onOpen} /></MemoryRouter></I18nextProvider>);
}

describe('«Читать дальше»', () => {
  it('говорит, какие главы рассказал сезон и с какой продолжить', async () => {
    await show([source({})]);
    expect(screen.getByRole('progressbar', { name: 'Главы, которые рассказало аниме: Фрирен' })).toBeInTheDocument();
    expect(screen.getByText('Здесь главы 61–80 из 160')).toBeInTheDocument();
    expect(screen.getByText('Дальше с главы 81')).toBeInTheDocument();
    expect(screen.getByText('Манга · 2020 · в дневнике')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'MangaUpdates' })).toHaveAttribute('href', url);
    expect(screen.getByRole('link', { name: 'Фрирен' })).toHaveAttribute('href', '/manga/300-sousou-no-frieren');
  });

  it('главы считают внутри сезонов: место называется сезоном, полоса берёт общий счёт', async () => {
    const in_season = { from: { season: 1, chapter: 0 }, to: { season: 1, chapter: 78 }, next: { season: 2, chapter: 0 } };
    const view = await show([source({ from: 1, to: 79, next: 80, total: 652, in_season })]);
    expect(screen.getByRole('progressbar')).toBeInTheDocument();
    expect(screen.getByText('Здесь сезон 1, главы 0–78. Всего глав: 652')).toBeInTheDocument();
    expect(screen.getByText('Дальше: сезон 2 с начала')).toBeInTheDocument();
    view.unmount();
    await show([source({ from: null, to: 190, next: 191, total: 652, in_season: { from: null, to: { season: 2, chapter: 110 }, next: { season: 2, chapter: 111 } } })]);
    expect(screen.getByText('Здесь по сезон 2, главу 110. Всего глав: 652')).toBeInTheDocument();
    expect(screen.getByText('Дальше: сезон 2, глава 111')).toBeInTheDocument();
  });

  it('без числа глав полосы нет, а дошедшее до конца аниме дальше не зовёт', async () => {
    const view = await show([source({ total: null, from: null })]);
    expect(screen.queryByRole('progressbar')).toBeNull();
    expect(screen.getByText('Здесь по главу 80')).toBeInTheDocument();
    view.unmount();
    await show([source({ next: null, total: 80, differs: true })]);
    expect(screen.getByText('Аниме рассказало всю историю')).toBeInTheDocument();
    expect(screen.queryByText(/Дальше с главы/)).toBeNull();
    expect(screen.getByText('Местами аниме расходится с первоисточником.')).toBeInTheDocument();
  });

  it('известен только том, а о главах неизвестного источника — ни слова', async () => {
    const view = await show([source({ from: null, to: null, next: null })]);
    expect(screen.getByText('Здесь по том 9')).toBeInTheDocument();
    expect(screen.queryByText('Аниме рассказало всю историю')).toBeNull();
    view.unmount();
    await show([source(null)]);
    expect(screen.getByRole('heading', { name: 'Читать дальше' })).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'MangaUpdates' })).toBeNull();
  });

  it('в шторке открывает мангу на месте, без первоисточника блока нет', async () => {
    const open = vi.fn();
    const view = await show([source({})], open);
    await userEvent.click(screen.getByRole('button', { name: 'Фрирен' }));
    expect(open).toHaveBeenCalledWith(300);
    view.unmount();
    const { container } = await show([]);
    expect(container).toBeEmptyDOMElement();
  });
});
