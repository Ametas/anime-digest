import { render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { Sheet } from '../Sheet';
import { SheetClosing } from '../Sheet/closing';
import { Medallion } from './Medallion';

it('добавляет знак вопроса только для скрытой иллюстрации', () => {
  const props = { tone: 'rare', label: 'Редкая', artwork: 'YWJj' } as const;
  const { rerender } = render(<Medallion {...props} mystery />);
  expect(screen.getByText('?')).toBeInTheDocument();
  rerender(<Medallion {...props} />);
  expect(screen.queryByText('?')).toBeNull();
  expect(screen.getByText('Редкая')).toBeInTheDocument();
});

it('в компактном виде подпись остаётся для скринридера, но не занимает места', () => {
  render(<Medallion tone="epic" label="Эпическая" artwork="YWJj" compact />);
  expect(screen.getByText('Эпическая').parentElement).toHaveAttribute('data-compact', 'true');
});

it('с движением рисует слои: окно с иллюстрацией и рамку своей редкости, у секрета картинку не вставляет', () => {
  const props = { tone: 'epic', label: 'Эпическая', artwork: 'YWJj', motion: 'reveal' } as const;
  const { container, rerender } = render(<Medallion {...props} />);
  expect(container.querySelectorAll('img')).toHaveLength(1);
  // по паре перьев на крыло и одно нижнее, кольцо, выемка и звезда
  expect(container.querySelectorAll('svg path')).toHaveLength(9);
  rerender(<Medallion {...props} mystery />);
  expect(container.querySelector('img')).toBeNull();
  expect(container.querySelector('[data-quiet]')).not.toBeNull();
});

it('геометрия рамок та же, что в картинке API, а цвета редкостей — токены', async () => {
  // Vite отдаёт такие адреса как строку, поэтому читаем с диска
  const { readFileSync } = await import('node:fs');
  const read = (path: string) => readFileSync(`${process.cwd()}/${path}`, 'utf8');
  const source = read('../../../api/src/services/diary/achievements/frames/wings.json');
  expect(read('src/primitives/Medallion/wings.json')).toBe(source);
  const tokens = read('src/tokens/tokens.css');
  for (const [tone, tier] of Object.entries((JSON.parse(source) as { tiers: Record<string, { color: string }> }).tiers)) {
    expect(tokens).toContain(`--award-${tone}: ${tier.color};`);
  }
});

it('превью играет, пока указатель на карточке, и молчит после открытия, пока фокус не вернётся', () => {
  const { container } = render(<ul><li><Medallion tone="rare" label="Редкая" artwork="YWJj" motion="preview" /><button type="button">Открыть</button></li></ul>);
  const card = container.querySelector('li')!;
  const playing = () => container.querySelector('[data-play]') !== null;
  const fire = (type: string, pointerType = 'mouse') => card.dispatchEvent(Object.assign(new Event(type), { pointerType }));
  fire('pointerenter', 'touch');
  expect(playing()).toBe(false);
  fire('pointerenter');
  expect(playing()).toBe(true);
  fire('pointerleave');
  expect(playing()).toBe(false);
  fire('pointerenter');
  screen.getByRole('button').click();
  expect(playing()).toBe(false);
  screen.getByRole('button').focus();
  // затемнение ушло из-под указателя: это не новое наведение
  fire('pointerenter');
  expect(playing()).toBe(false);
});

it('в открытой карточке сценарий начинается сразу и отменяется при закрытии', () => {
  const card = (closing: boolean) => <SheetClosing value={closing}><Medallion tone="mythic" label="Мифическая" artwork="YWJj" motion="reveal" origin={{ current: null }} /></SheetClosing>;
  const { container, rerender } = render(card(false));
  expect(container.querySelector('[data-play]')).not.toBeNull();
  rerender(card(true));
  expect(container.querySelector('[data-play]')).toBeNull();
});

it('перелёт совмещает центры знаков, при закрытии возвращает знак и восстанавливает источник', () => {
  const media = vi.spyOn(window, 'matchMedia').mockReturnValue(window.matchMedia('all'));
  const hide = { cancel: vi.fn() };
  const origin = { current: document.createElement('span') };
  origin.current.animate = vi.fn().mockReturnValue(hide);
  origin.current.getBoundingClientRect = () => new DOMRect(10, 20, 100, 100);
  const fly = vi.fn().mockReturnValue({ cancel: vi.fn() });
  const bounds = vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue(new DOMRect(200, 300, 200, 200));
  const original = HTMLElement.prototype.animate;
  HTMLElement.prototype.animate = fly;
  try {
    const props = { tone: 'rare', label: 'Редкая', artwork: 'YWJj', motion: 'reveal', origin } as const;
    // настоящая шторка: при закрытии она не перерисовывает содержимое, и знак узнаёт о нём только через контекст
    const card = (open: boolean) => <Sheet open={open} onOpenChange={() => undefined} variant="popup" title="Знак" closeLabel="Закрыть"><Medallion {...props} /></Sheet>;
    const { rerender, unmount } = render(card(true));
    const start = 'translate(-240px, -330px) scale(0.5)';
    expect(fly.mock.calls[0]?.[0].transform).toEqual([start, 'none']);
    rerender(card(false));
    expect(fly.mock.calls[1]?.[0].transform[1]).toBe(start);
    unmount();
    expect(hide.cancel).toHaveBeenCalled();
  } finally {
    bounds.mockRestore();
    media.mockRestore();
    HTMLElement.prototype.animate = original;
  }
});

it('картинка по ссылке (загруженная иконка) вытесняет встроенную, без ссылки рисуется встроенная', () => {
  const props = { tone: 'epic', label: 'Эпическая', artwork: 'YWJj', motion: 'preview' } as const;
  const { container, rerender } = render(<Medallion {...props} artworkUrl="/api/v1/achievements/art/x/epic?v=2&size=256" />);
  const srcs = () => [...container.querySelectorAll('img')].map((i) => i.getAttribute('src'));
  expect(srcs()).toEqual(['/api/v1/achievements/art/x/epic?v=2&size=256']);
  rerender(<Medallion {...props} />);
  expect(srcs()).toEqual(['data:image/svg+xml;base64,YWJj']);
});
