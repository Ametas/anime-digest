import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Stat } from './Stat';

describe('Stat', () => {
  it('показывает подпись, значение и подсказку', () => {
    render(<Stat label="Пользователи" value="1 204" hint="+3% за 7 дней" />);
    expect(screen.getByText('Пользователи')).toBeInTheDocument();
    expect(screen.getByText('1 204')).toBeInTheDocument();
    expect(screen.getByText('+3% за 7 дней')).toBeInTheDocument();
  });
});
