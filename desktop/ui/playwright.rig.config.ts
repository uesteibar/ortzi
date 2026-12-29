// The browser proof against a rig gateway: `just desktop-rig-e2e`, not part of `desktop-e2e`.
import { defineConfig } from '@playwright/test';
import base from './playwright.config';

export default defineConfig({ ...base, testMatch: '*.rig.ts', fullyParallel: false });
