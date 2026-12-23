import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Toaster, toast } from './Toaster';

describe('Toaster', () => {
  it('показывает уведомление вверху и отличает удачу от ошибки', async () => {
    render(<Toaster label="Уведомления" />);
    act(() => { toast.success('Сохранено'); toast.error('Не вышло'); });
    const ok = (await screen.findByText('Сохранено')).closest('[data-sonner-toast]');
    expect(ok).toHaveAttribute('data-type', 'success');
    expect(ok).toHaveAttribute('data-y-position', 'top');
    expect(screen.getByText('Не вышло').closest('[data-sonner-toast]')).toHaveAttribute('data-type', 'error');
  });

  it('действие в уведомлении — кнопка', async () => {
    const onClick = vi.fn();
    render(<Toaster />);
    act(() => { toast.success('В дневнике', { action: { label: 'Открыть', onClick } }); });
    await userEvent.click(await screen.findByRole('button', { name: 'Открыть' }));
    expect(onClick).toHaveBeenCalledOnce();
  });
});
