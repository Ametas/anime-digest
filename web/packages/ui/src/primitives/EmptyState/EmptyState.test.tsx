import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { EmptyState } from './EmptyState';

describe('EmptyState', () => {
  it('слово, пояснение и действие', () => {
    render(<EmptyState title="Здесь пока пусто" action={<a href="/search">Найти аниме</a>}>Добавьте тайтл через поиск.</EmptyState>);
    expect(screen.getByText('Здесь пока пусто')).toBeInTheDocument();
    expect(screen.getByText('Добавьте тайтл через поиск.')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Найти аниме' })).toBeInTheDocument();
  });
});
