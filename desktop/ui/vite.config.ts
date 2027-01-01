import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [react()],
  // The provider marks are one folder with the phone, outside this one.
  server: { host: '127.0.0.1', fs: { allow: ['.', '../../assets/provider-marks'] } },
  preview: { host: '127.0.0.1' },
  test: { include: ['src/**/*.test.ts'] },
});
