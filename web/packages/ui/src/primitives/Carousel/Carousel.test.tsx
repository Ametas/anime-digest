import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Carousel } from './Carousel';

function setup() {
  render(
    <Carousel label="Тайтлы франшизы" prevLabel="Назад" nextLabel="Дальше">
      <li>Первый</li>
      <li>Второй</li>
    </Carousel>,
  );
  const track = screen.getByRole('list');
  const scrollBy = vi.fn();
  track.scrollBy = scrollBy;
  Object.defineProperties(track, { clientWidth: { value: 400, configurable: true }, scrollWidth: { value: 1200, configurable: true } });
  fireEvent.scroll(track); // размеры заданы после монтирования: замер края повторяется на прокрутке
  return { track, scrollBy };
}

describe('Carousel', () => {
  it('группа с подписью, кнопки листают на 85% ширины', async () => {
    const { scrollBy } = setup();
    expect(screen.getByRole('group', { name: 'Тайтлы франшизы' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Дальше' }));
    expect(scrollBy).toHaveBeenCalledWith(expect.objectContaining({ left: 340 }));
  });

  it('кнопка «Назад» листает в обратную сторону; у начала она выключена', async () => {
    const { track, scrollBy } = setup();
    expect(screen.getByRole('button', { name: 'Назад' })).toBeDisabled();
    Object.defineProperty(track, 'scrollLeft', { value: 400, configurable: true });
    fireEvent.scroll(track);
    await userEvent.click(screen.getByRole('button', { name: 'Назад' }));
    expect(scrollBy).toHaveBeenCalledWith(expect.objectContaining({ left: -340 }));
  });
});

it('ряд с заголовком показывает стрелки только при переполнении', () => {
  render(<Carousel heading={<h3>Смотрю</h3>} label="Смотрю" prevLabel="Назад" nextLabel="Дальше"><li>Тайтл</li></Carousel>);
  expect(screen.queryByRole('button')).toBeNull();
  const track = screen.getByRole('list');
  Object.defineProperties(track, { clientWidth: { value: 300 }, scrollWidth: { value: 600 } });
  fireEvent.scroll(track);
  expect(screen.getByRole('button', { name: 'Дальше' }).parentElement?.parentElement).toContainElement(screen.getByRole('heading'));
});
