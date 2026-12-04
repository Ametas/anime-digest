import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

// Общие заглушки jsdom и очистка DOM живут один раз, в packages/ui.
export default defineConfig({
  test: { environment: 'jsdom', globals: true, setupFiles: [fileURLToPath(import.meta.resolve('@anime-hub/ui/test-setup'))] },
});
