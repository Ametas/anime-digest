import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { Reveal } from './Reveal';

describe('Reveal', () => {
  it('показывает содержимое, пока открыт, и убирает его после закрытия', () => {
    const { rerender } = render(<Reveal open>Состав франшизы</Reveal>);
    expect(screen.getByText('Состав франшизы')).toBeInTheDocument();
    rerender(<Reveal open={false}>Состав франшизы</Reveal>);
    expect(screen.queryByText('Состав франшизы')).toBeNull();
  });

  it('сообщает, когда содержимое убрано после закрытия', () => {
    const onExited = vi.fn();
    const { rerender } = render(<Reveal open onExited={onExited}>Состав</Reveal>);
    expect(onExited).not.toHaveBeenCalled();
    rerender(<Reveal open={false} onExited={onExited}>Состав</Reveal>);
    expect(onExited).toHaveBeenCalledTimes(1);
  });
});
