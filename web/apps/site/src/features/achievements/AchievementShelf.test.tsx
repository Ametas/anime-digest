import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { describe, expect, it } from 'vitest';
import site from '../../../locales/ru/site.json';
import { AchievementShelf, type Shelf } from './AchievementShelf';

const art = 'PHN2Zz48L3N2Zz4=';
const shelf: Shelf = {
  unlocked: 2, total: 10, mascot: 'kai',
  items: [
    { code: 'loyal_dog', secret: true, title: 'Верный пёс', condition: null, metric: null, goal: 2, rarity: 'epic', artwork: art, unlocked_at: '2026-12-14T10:00:00Z' },
    { code: 'habit', secret: false, title: null, condition: null, metric: 'best_streak', goal: 7, rarity: 'uncommon', artwork: art, unlocked_at: '2026-12-10T10:00:00Z' },
  ],
};

async function mount(ui: React.ReactElement) {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(<I18nextProvider i18n={i18n}><UiProvider><MemoryRouter>{ui}</MemoryRouter></UiProvider></I18nextProvider>);
}

describe('полка достижений', () => {
  it('у другого человека: название секретной награды видно, условие закрыто, пока зритель не получил такую же', async () => {
    await mount(<AchievementShelf shelf={shelf} />);
    expect(screen.getByText('2 из 10')).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Вся коллекция' })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: /Верный пёс/ }));
    const popup = await screen.findByRole('dialog', { name: 'Верный пёс' });
    expect(within(popup).getByText('Условие видно тем, кто получил такую же награду')).toBeInTheDocument();
    expect(within(popup).getByText(/Получено 14 декабря 2026/)).toBeInTheDocument();
  });

  it('у владельца: условие видно, есть ссылка на полную коллекцию', async () => {
    const own: Shelf = { ...shelf, items: [{ ...shelf.items[0]!, condition: 'Полностью посмотреть два сезона', artwork_url: '/api/v1/achievements/art/x/epic?v=2', replies: { kai: 'Хороший мальчик.' } }] };
    const { baseElement } = await mount(<AchievementShelf shelf={own} self />);
    expect(baseElement.querySelector('img[src="/api/v1/achievements/art/x/epic?v=2&size=256"]')).not.toBeNull();
    expect(screen.getByRole('link', { name: 'Вся коллекция' })).toHaveAttribute('href', '/stats');
    await userEvent.click(screen.getByRole('button', { name: /Верный пёс/ }));
    const popup = await screen.findByRole('dialog', { name: 'Верный пёс' });
    expect(within(popup).getByText(/Полностью посмотреть два сезона/)).toBeInTheDocument();
    expect(within(popup).getByText('Хороший мальчик.'), 'своя реплика из конструктора вместо общей').toBeInTheDocument();
    expect(baseElement.querySelector('img[src="/api/v1/achievements/art/x/epic?v=2&size=512"]')).not.toBeNull();
  });

  it('«Любимец маскота» говорит голосом своего маскота, а не маскота дня', async () => {
    const favorite: Shelf = { ...shelf, items: [{ code: 'favorite_aya_2', secret: false, mascot: 'aya', title: 'Слабость Аи', condition: 'Досмотреть 10 аниме, которые посоветовала Ая', metric: 'followed_advice', goal: 10, rarity: 'epic', artwork: art, unlocked_at: '2026-12-24T10:00:00Z' }] };
    await mount(<AchievementShelf shelf={favorite} />);
    expect(screen.getByText(/которые посоветовала Ая/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: /Слабость Аи/ }));
    const popup = await screen.findByRole('dialog', { name: 'Слабость Аи' });
    expect(within(popup).getByText(/у меня к тебе слабость/)).toBeInTheDocument();
  });

  it('пустая полка объясняет, что часть наград секретная', async () => {
    await mount(<AchievementShelf shelf={{ unlocked: 0, total: 10, items: [], mascot: 'aya' }} self />);
    expect(screen.getByText(/условие видно только после получения/)).toBeInTheDocument();
  });
});
