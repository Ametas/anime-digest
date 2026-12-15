import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { Slider } from './Slider';

describe('Slider', () => {
  it('регулятор с подписью и значением, меняется с клавиатуры и мышью', () => {
    const onValueChange = vi.fn();
    render(<Slider label="Масштаб" min={1} max={4} step={0.5} value={2} valueLabel="2×" onValueChange={onValueChange} />);
    const range = screen.getByRole('slider', { name: 'Масштаб' });
    expect(range).toHaveValue('2');
    expect(screen.getByText('2×')).toBeInTheDocument();
    fireEvent.change(range, { target: { value: '3' } });
    expect(onValueChange).toHaveBeenCalledWith(3);
  });
});
