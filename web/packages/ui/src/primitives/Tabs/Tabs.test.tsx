import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { Tabs, TabsContent, TabsList, TabsTrigger } from './Tabs';

describe('Tabs', () => {
  it('вкладки переключаются кликом и стрелками', async () => {
    render(
      <Tabs defaultValue="a">
        <TabsList aria-label="Статусы">
          <TabsTrigger value="a">Смотрю</TabsTrigger>
          <TabsTrigger value="b">В планах</TabsTrigger>
        </TabsList>
        <TabsContent value="a">первая</TabsContent>
        <TabsContent value="b">вторая</TabsContent>
      </Tabs>,
    );
    expect(screen.getByRole('tab', { name: 'Смотрю', selected: true })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('tab', { name: 'В планах' }));
    expect(screen.getByRole('tabpanel')).toHaveTextContent('вторая');
    screen.getByRole('tab', { name: 'В планах' }).focus();
    await userEvent.keyboard('{ArrowLeft}');
    expect(screen.getByRole('tab', { name: 'Смотрю', selected: true })).toBeInTheDocument();
  });
});
