import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Progress } from './Progress';

describe('Progress', () => {
  it('роль progressbar с именем и значением, значение зажато в 0–100', () => {
    const { rerender } = render(<Progress aria-label="Записей" value={40} />);
    expect(screen.getByRole('progressbar', { name: 'Записей' })).toHaveAttribute('aria-valuenow', '40');
    rerender(<Progress aria-label="Записей" value={250} />);
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '100');
  });

  it('начало отрезка приглушает пройденное и не выходит за значение', () => {
    const { container, rerender } = render(<Progress aria-label="Главы" value={55} from={40} />);
    const before = () => container.querySelector('[aria-hidden]');
    expect(before()).not.toBeNull();
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuemax', '100');
    rerender(<Progress aria-label="Главы" value={55} />);
    expect(before()).toBeNull();
  });
});
