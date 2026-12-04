import type { Meta, StoryObj } from '@storybook/react-vite';
import { Tabs, TabsContent, TabsList, TabsTrigger } from './Tabs';

const meta = { title: 'Tabs', component: Tabs } satisfies Meta<typeof Tabs>;
export default meta;

export const Basic: StoryObj = {
  render: () => (
    <Tabs defaultValue="watching">
      <TabsList aria-label="Статус">
        <TabsTrigger value="watching">Смотрю</TabsTrigger>
        <TabsTrigger value="planned">В планах</TabsTrigger>
      </TabsList>
      <TabsContent value="watching">Список «Смотрю»</TabsContent>
      <TabsContent value="planned">Список «В планах»</TabsContent>
    </Tabs>
  ),
};

export const WithCounts: StoryObj = {
  render: () => (
    <Tabs defaultValue="watching">
      <TabsList aria-label="Статус">
        <TabsTrigger value="watching" count="12">Смотрю</TabsTrigger>
        <TabsTrigger value="planned" count="4">В планах</TabsTrigger>
      </TabsList>
    </Tabs>
  ),
};
