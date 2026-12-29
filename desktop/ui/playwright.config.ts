import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: 'e2e',
  testMatch: '*.spec.ts',
  reporter: 'list',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  use: { headless: true, viewport: { width: 1440, height: 900 } },
});
