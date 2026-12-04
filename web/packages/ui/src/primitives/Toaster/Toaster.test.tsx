import { act, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Toaster, toast } from './Toaster';

describe('Toaster', () => {
  it('показывает уведомление', async () => {
    render(<Toaster />);
    act(() => { toast('Сохранено'); });
    expect(await screen.findByText('Сохранено')).toBeInTheDocument();
  });
});
