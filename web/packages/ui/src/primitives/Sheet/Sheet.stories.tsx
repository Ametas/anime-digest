import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { Button } from '../Button';
import { Sheet } from './Sheet';

const meta = { title: 'Sheet', component: Sheet } satisfies Meta<typeof Sheet>;
export default meta;

function SheetDemo() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button onClick={() => setOpen(true)}>Открыть шторку</Button>
      <Sheet open={open} onOpenChange={setOpen} title="Фильтры" description="Выберите, что показывать" closeLabel="Закрыть">
        Содержимое шторки
      </Sheet>
    </>
  );
}

export const Basic: StoryObj = { render: () => <SheetDemo /> };

function HeroDemo() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button onClick={() => setOpen(true)}>Открыть карточку</Button>
      <Sheet open={open} onOpenChange={setOpen} title="Данданн" closeLabel="Закрыть" variant="hero">
        <p>Обложка и содержимое карточки</p>
      </Sheet>
    </>
  );
}

export const Hero: StoryObj = { render: () => <HeroDemo /> };

function NarrowDemo() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button onClick={() => setOpen(true)}>Открыть настройки</Button>
      <Sheet open={open} onOpenChange={setOpen} title="Настройки" closeLabel="Закрыть" size="narrow">
        <p>Узкая шторка для форм и настроек</p>
      </Sheet>
    </>
  );
}

export const Narrow: StoryObj = { render: () => <NarrowDemo /> };
