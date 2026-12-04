import type { Preview } from '@storybook/react-vite';
import '../src/styles.css';
import { UiProvider } from '../src/UiProvider';

const preview: Preview = {
  globalTypes: {
    look: { description: 'Тема', toolbar: { icon: 'mirror', items: ['night', 'light'], dynamicTitle: true } },
    season: { description: 'Сезон', toolbar: { icon: 'calendar', items: ['winter', 'spring', 'summer', 'autumn'], dynamicTitle: true } },
  },
  initialGlobals: { look: 'night', season: 'winter' },
  decorators: [
    (Story, { globals }) => {
      document.documentElement.dataset.look = globals.look;
      document.documentElement.dataset.season = globals.season;
      return (
        <UiProvider>
          <div style={{ padding: '1rem' }}>
            <Story />
          </div>
        </UiProvider>
      );
    },
  ],
  parameters: { layout: 'fullscreen', controls: { expanded: true } },
};

export default preview;
