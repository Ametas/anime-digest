import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Placeholder } from './Placeholder';

describe('Placeholder', () => {
  it('раздел с заголовком, меткой и пояснением', () => {
    render(<Placeholder title="Дайджесты" label="Скоро">Подборки появятся позже</Placeholder>);
    expect(screen.getByRole('heading', { level: 3, name: 'Дайджесты' })).toBeInTheDocument();
    expect(screen.getByText('Скоро')).toBeInTheDocument();
    expect(screen.getByText('Подборки появятся позже')).toBeInTheDocument();
  });

  it('без заголовка — только метка', () => {
    render(<Placeholder label="Скоро" />);
    expect(screen.queryByRole('heading')).toBeNull();
    expect(screen.getByText('Скоро')).toBeInTheDocument();
  });

  it('серые полоски скрыты от скринридера', () => {
    const { container } = render(<Placeholder title="Лента" label="Скоро" />);
    expect(container.querySelectorAll('[aria-hidden="true"]')).toHaveLength(2);
  });
});
