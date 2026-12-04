import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Switch } from './Switch';

describe('Switch', () => {
  it('роль switch, меняется кликом и клавишей Space', async () => {
    const onChange = vi.fn();
    render(<Switch aria-label="Эффекты" onCheckedChange={onChange} />);
    const sw = screen.getByRole('switch', { name: 'Эффекты' });
    expect(sw).toHaveAttribute('aria-checked', 'false');
    await userEvent.click(sw);
    expect(onChange).toHaveBeenLastCalledWith(true);
    sw.focus();
    await userEvent.keyboard(' ');
    expect(onChange).toHaveBeenLastCalledWith(false);
  });
});
