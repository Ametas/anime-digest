import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { PageHeader } from './PageHeader';

describe('PageHeader', () => {
  it('заголовок первого уровня без точки в имени и подпись рядом', () => {
    render(<PageHeader title="Дневник" caption="пятница, 4 декабря" />);
    expect(screen.getByRole('heading', { level: 1, name: 'Дневник' })).toBeInTheDocument();
    expect(screen.getByText('пятница, 4 декабря')).toBeInTheDocument();
  });

  it('без подписи её нет', () => {
    const { container } = render(<PageHeader title="Поиск" />);
    expect(container.querySelector('p')).toBeNull();
  });
});
