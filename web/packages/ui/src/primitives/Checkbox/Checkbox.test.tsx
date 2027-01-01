import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { Checkbox } from './Checkbox';

it('меняется кликом и пробелом, а с Shift сообщает о диапазоне', async () => {
  const onChange = vi.fn();
  render(<Checkbox label="Выбрать" hideLabel checked={false} onCheckedChange={onChange} />);
  const box = screen.getByRole('checkbox', { name: 'Выбрать' });
  await userEvent.click(box);
  expect(onChange).toHaveBeenLastCalledWith(true, { range: false });
  await userEvent.keyboard(' ');
  expect(onChange).toHaveBeenCalledTimes(2);
  const user = userEvent.setup();
  await user.keyboard('{Shift>}');
  await user.click(box);
  expect(onChange).toHaveBeenLastCalledWith(true, { range: true });
});
