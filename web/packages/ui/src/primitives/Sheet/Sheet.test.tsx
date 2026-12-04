import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Sheet } from './Sheet';

describe('Sheet', () => {
  it('диалог с заголовком; закрывается кнопкой и Esc', async () => {
    const onOpenChange = vi.fn();
    render(<Sheet open onOpenChange={onOpenChange} title="Карточка" closeLabel="Закрыть">тело</Sheet>);
    expect(screen.getByRole('dialog', { name: 'Карточка' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Закрыть' }));
    expect(onOpenChange).toHaveBeenCalledWith(false);
    onOpenChange.mockClear();
    await userEvent.keyboard('{Escape}');
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it('закрытая шторка ничего не рисует', () => {
    render(<Sheet open={false} onOpenChange={() => {}} title="Карточка" closeLabel="Закрыть">тело</Sheet>);
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});
