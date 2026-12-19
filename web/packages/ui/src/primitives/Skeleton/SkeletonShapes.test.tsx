import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { SkeletonCards, SkeletonGroup, SkeletonList, SkeletonSettings, SkeletonText } from './SkeletonShapes';

describe('заглушки по форме экрана', () => {
  it('список: строки с миниатюрой и хвостом; с подписью — статус', () => {
    const { container } = render(<SkeletonList rows={3} thumb="round" trailing aria-label="Загружаем друзей" />);
    expect(screen.getByRole('status', { name: 'Загружаем друзей' })).toBeTruthy();
    expect(container.querySelectorAll('li')).toHaveLength(3);
    expect(container.querySelectorAll('li:first-child [aria-hidden="true"]')).toHaveLength(4);
  });

  it('составная заглушка — статус с подписью и «занято»', () => {
    render(<SkeletonGroup aria-label="Загружаем страницу"><SkeletonText lines={2} /></SkeletonGroup>);
    expect(screen.getByRole('status', { name: 'Загружаем страницу' })).toHaveAttribute('aria-busy', 'true');
  });

  it('карточки, абзац и настройки — нужное число, без подписи роли нет', () => {
    const cards = render(<SkeletonCards count={4} rail />);
    expect(cards.container.querySelectorAll('[aria-hidden="true"]')).toHaveLength(12);
    expect(screen.queryByRole('status')).toBeNull();
    const text = render(<SkeletonText lines={3} />);
    expect(text.container.querySelectorAll('[aria-hidden="true"]')).toHaveLength(3);
    const settings = render(<SkeletonSettings rows={2} />);
    expect(settings.container.querySelectorAll('[aria-hidden="true"]')).toHaveLength(6);
  });
});
