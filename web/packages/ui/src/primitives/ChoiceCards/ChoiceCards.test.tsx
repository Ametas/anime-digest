import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { ChoiceCards } from './ChoiceCards';

describe('ChoiceCards', () => {
  it('ровно один выбор: стрелки ходят по карточкам, повторный клик выбор не снимает', async () => {
    const onChange = vi.fn();
    const options = ['a', 'b'].map((v) => ({ value: v, label: `Карта ${v}`, content: <i>{v}</i> }));
    render(<ChoiceCards aria-label="Карты" value="a" onValueChange={onChange} options={options} />);
    expect(screen.getByRole('radio', { name: 'Карта a' })).toBeChecked();
    await userEvent.click(screen.getByRole('radio', { name: 'Карта a' }));
    expect(onChange).not.toHaveBeenCalled();
    await userEvent.keyboard('{ArrowRight}{Enter}');
    expect(onChange).toHaveBeenCalledWith('b');
  });
});
