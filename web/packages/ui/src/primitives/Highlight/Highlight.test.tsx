import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Highlight } from './Highlight';

describe('Highlight', () => {
  it('выделяет вхождение без учёта регистра', () => {
    const { container } = render(<Highlight text="Провожающая Фрирен" query="фрирен" />);
    expect(container.querySelector('mark')).toHaveTextContent('Фрирен');
    expect(container).toHaveTextContent('Провожающая Фрирен');
  });

  it('без запроса или вхождения — текст как есть', () => {
    const { container } = render(<Highlight text="Данданн" query="  " />);
    expect(container.querySelector('mark')).toBeNull();
    expect(container).toHaveTextContent('Данданн');
  });

  it('готовые куски считает в символах Unicode', () => {
    const { container } = render(<Highlight text="😀а бвг де" ranges={[{ start: 3, end: 6 }, { start: 7, end: 9 }]} />);
    expect([...container.querySelectorAll('mark')].map((m) => m.textContent)).toEqual(['бвг', 'де']);
    expect(container).toHaveTextContent('😀а бвг де');
  });

  it('разметку в тексте не исполняет', () => {
    const { container } = render(<Highlight text="<b>x</b>" query="x" />);
    expect(container.querySelector('b')).toBeNull();
  });
});
