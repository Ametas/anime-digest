import { render } from '@testing-library/react';
import { expect, it } from 'vitest';
import { Avatar, initialOf } from './Avatar';

it('берёт первую букву имени, в том числе из эмодзи-пар', () => {
  expect(initialOf('  аня')).toBe('А');
  expect(initialOf('🦊 Лиса')).toBe('🦊');
  expect(initialOf('')).toBe('?');
});

it('цвет зависит только от человека, скринридер кружок пропускает', () => {
  const { container } = render(<><Avatar name="Аня" seed={7} /><Avatar name="Аня" seed={7} size="xs" /><Avatar name="Аня" seed={8} /></>);
  const [a, b, c] = Array.from(container.children, (el) => /tone\d/.exec(el.className)![0]);
  expect(a).toBe(b);
  expect(a).not.toBe(c);
  expect(container.firstElementChild).toHaveAttribute('aria-hidden', 'true');
});
