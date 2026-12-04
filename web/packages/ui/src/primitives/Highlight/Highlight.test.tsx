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

  it('разметку в тексте не исполняет', () => {
    const { container } = render(<Highlight text="<b>x</b>" query="x" />);
    expect(container.querySelector('b')).toBeNull();
  });
});
