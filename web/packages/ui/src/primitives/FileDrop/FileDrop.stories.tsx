import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { FileDrop } from './FileDrop';

const meta = { title: 'FileDrop', component: FileDrop } satisfies Meta<typeof FileDrop>;
export default meta;

function Demo({ disabled }: { disabled?: boolean }) {
  const [name, setName] = useState('');
  return (
    <FileDrop label="Выберите изображение" accept="image/*" disabled={disabled} onFiles={([f]) => setName(f?.name ?? '')}>
      <b>{name || 'Перетащите кадр сюда или нажмите'}</b>
      <span>JPEG, PNG, WebP или GIF</span>
    </FileDrop>
  );
}

export const Default: StoryObj = { render: () => <Demo /> };
export const Disabled: StoryObj = { render: () => <Demo disabled /> };
