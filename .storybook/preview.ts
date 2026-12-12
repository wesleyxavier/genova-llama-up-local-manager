import type { Preview } from '@storybook/angular-vite';
import '../src/styles.css';

const preview: Preview = {
  parameters: {
    layout: 'padded',
    controls: {
      matchers: { color: /(background|color)$/i, date: /Date$/i },
    },
    backgrounds: { disable: true },
    a11y: {
      // axe roda em cada story; falha o smoke-test em violações.
      test: 'error',
    },
  },
  decorators: [
    (storyFn) => {
      if (typeof document !== 'undefined') {
        document.documentElement.dataset['theme'] = 'light';
      }
      return storyFn();
    },
  ],
};

export default preview;
