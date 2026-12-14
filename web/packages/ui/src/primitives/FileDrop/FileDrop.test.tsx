import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { FileDrop } from './FileDrop';

const png = new File(['x'], 'frame.png', { type: 'image/png' });
const text = new File(['x'], 'note.txt', { type: 'text/plain' });

describe('FileDrop', () => {
  it('выбор файла через нативное поле отдаёт только подходящие файлы', async () => {
    const onFiles = vi.fn();
    render(<FileDrop label="Кадр" accept="image/*" onFiles={onFiles}><b>Выберите</b></FileDrop>);
    await userEvent.upload(screen.getByLabelText('Кадр'), [png, text], { applyAccept: false });
    expect(onFiles).toHaveBeenCalledWith([png]);
  });

  it('перетаскивание передаёт файл, неподходящий тип игнорируется', () => {
    const onFiles = vi.fn();
    render(<FileDrop label="Кадр" accept="image/*" onFiles={onFiles}><b>Зона</b></FileDrop>);
    const zone = screen.getByText('Зона').closest('label')!;
    fireEvent.drop(zone, { dataTransfer: { files: [text] } });
    expect(onFiles).not.toHaveBeenCalled();
    fireEvent.drop(zone, { dataTransfer: { files: [png] } });
    expect(onFiles).toHaveBeenCalledWith([png]);
  });

  it('выключенная зона файлы не принимает', () => {
    const onFiles = vi.fn();
    render(<FileDrop label="Кадр" disabled onFiles={onFiles}><b>Зона</b></FileDrop>);
    fireEvent.drop(screen.getByText('Зона').closest('label')!, { dataTransfer: { files: [png] } });
    expect(onFiles).not.toHaveBeenCalled();
    expect(screen.getByLabelText('Кадр')).toBeDisabled();
  });
});
