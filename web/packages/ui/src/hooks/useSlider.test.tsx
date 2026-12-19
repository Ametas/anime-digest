import { render } from '@testing-library/react';
import { useRef } from 'react';
import { describe, expect, it } from 'vitest';
import { useSlider } from './useSlider';

function Probe({ active }: { active: string }) {
  const ref = useRef<HTMLDivElement>(null);
  useSlider(ref, '[data-on]', active);
  return (
    <div ref={ref} data-testid="root">
      <button data-on={active === 'a' ? '' : undefined}>a</button>
      <button data-on={active === 'b' ? '' : undefined}>b</button>
    </div>
  );
}

describe('useSlider', () => {
  it('индикатор виден, когда есть выбранный элемент, и скрыт, когда выбранного нет', () => {
    const { getByTestId, rerender } = render(<Probe active="a" />);
    expect(getByTestId('root').style.getPropertyValue('--sl-o')).toBe('1');
    rerender(<Probe active="none" />);
    expect(getByTestId('root').style.getPropertyValue('--sl-o')).toBe('0');
  });

  it('размеры выбранного пишутся в переменные', () => {
    const { getByTestId } = render(<Probe active="b" />);
    const style = getByTestId('root').style;
    for (const v of ['--sl-x', '--sl-y', '--sl-w', '--sl-h']) expect(style.getPropertyValue(v)).toMatch(/px$/);
  });

  it('скрытый выбранный элемент пропускается: индикатор встаёт на следующий показанный, а если показанных нет — прячется', () => {
    const Hidden = ({ fallback }: { fallback: boolean }) => {
      const ref = useRef<HTMLDivElement>(null);
      useSlider(ref, '[data-on]', fallback);
      return (
        <div ref={ref} data-testid="root">
          <button data-on="" style={{ display: 'none' }}>скрытый</button>
          {fallback && <button data-on="">ещё</button>}
        </div>
      );
    };
    const { getByTestId, rerender } = render(<Hidden fallback />);
    expect(getByTestId('root').style.getPropertyValue('--sl-o')).toBe('1');
    rerender(<Hidden fallback={false} />);
    expect(getByTestId('root').style.getPropertyValue('--sl-o')).toBe('0');
  });
});
