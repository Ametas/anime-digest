import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { Reveal } from './Reveal';

const frame = () => act(() => new Promise<void>((resolve) => requestAnimationFrame(() => resolve())));

describe('Reveal', () => {
  it('показывает содержимое, пока открыт, и убирает его после закрытия', async () => {
    const { rerender } = render(<Reveal open>Состав франшизы</Reveal>);
    expect(screen.getByText('Состав франшизы')).toBeInTheDocument();
    rerender(<Reveal open={false}>Состав франшизы</Reveal>);
    expect(screen.queryByText('Состав франшизы')).toBeNull();
  });

  it('`still`: открытый с начала не выезжает, а закрывается и открывается как обычно', () => {
    const { container, rerender } = render(<Reveal open still>Состав</Reveal>);
    expect(container.firstElementChild).toHaveAttribute('data-open');
    rerender(<Reveal open={false} still>Состав</Reveal>);
    expect(screen.queryByText('Состав')).toBeNull();
    rerender(<Reveal open still>Состав</Reveal>);
    expect(container.firstElementChild).not.toHaveAttribute('data-open');
  });

  it('при «уменьшить движение» сообщает об открытии и закрытии сразу', async () => {
    const onOpened = vi.fn();
    const onExited = vi.fn();
    const { rerender } = render(<Reveal open onOpened={onOpened} onExited={onExited}>Состав</Reveal>);
    await frame();
    expect(onOpened).toHaveBeenCalledTimes(1);
    rerender(<Reveal open={false} onOpened={onOpened} onExited={onExited}>Состав</Reveal>);
    expect(onExited).toHaveBeenCalledTimes(1);
  });

  it('с анимацией: раскрывается на следующем кадре, об открытии и закрытии сообщает по окончании перехода', async () => {
    const reduce = vi.spyOn(window, 'matchMedia').mockImplementation(((query: string) => ({ matches: false, media: query, addEventListener() {}, removeEventListener() {} })) as unknown as typeof window.matchMedia);
    const onOpening = vi.fn();
    const onOpened = vi.fn();
    const onExited = vi.fn();
    const { container, rerender } = render(<Reveal open onOpening={onOpening} onOpened={onOpened} onExited={onExited}>Состав</Reveal>);
    const block = container.firstElementChild as HTMLElement;
    expect(block).not.toHaveAttribute('data-open');
    expect(onOpening).not.toHaveBeenCalled();
    await frame();
    expect(block).toHaveAttribute('data-open');
    // о начале раскрытия сообщаем сразу, не дожидаясь конца перехода
    expect(onOpening).toHaveBeenCalledTimes(1);
    expect(onOpened).not.toHaveBeenCalled();
    const end = () => fireEvent.transitionEnd(block, { propertyName: 'grid-template-rows' });
    end();
    expect(onOpened).toHaveBeenCalledTimes(1);
    // содержимое снаружи уже убрали, но пока блок сворачивается, оно на экране
    rerender(<Reveal open={false} onOpened={onOpened} onExited={onExited}>{null}</Reveal>);
    expect(screen.getByText('Состав')).toBeInTheDocument();
    end();
    expect(screen.queryByText('Состав')).toBeNull();
    expect(onExited).toHaveBeenCalledTimes(1);
    reduce.mockRestore();
  });
});
