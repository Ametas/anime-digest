import { render } from '@testing-library/react';
import { expect, it } from 'vitest';
import { PHASES, Garland } from './Garland';
import { garlandShape } from './festive';

it('лампочки мигают группами: каждая мигающая группа — отдельный слой видеокарты, и их число не растёт с шириной экрана', () => {
  window.innerWidth = 3440;
  const { container } = render(<Garland />);
  expect(container.querySelectorAll('[data-ambient]')).toHaveLength(PHASES);
  expect(container.querySelectorAll('rect')).toHaveLength(garlandShape(3440).bulbs.length);
});
