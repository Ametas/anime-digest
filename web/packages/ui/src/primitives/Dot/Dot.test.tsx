import { render } from '@testing-library/react';
import { expect, it } from 'vitest';
import { Dot } from './Dot';

it('точка скрыта от скринридера, круги только у живой', () => {
  const { container, rerender } = render(<Dot tone="ok" />);
  expect(container.firstElementChild).toHaveAttribute('aria-hidden', 'true');
  expect(container.querySelector('[data-ambient]')).toBeNull();
  rerender(<Dot tone="ok" live />);
  expect(container.querySelector('[data-ambient]')).not.toBeNull();
});
