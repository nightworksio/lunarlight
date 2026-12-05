import { defineConfig, mergeConfig } from 'vitest/config';

import config from './vitest.config.js';

// What is run for every mutant. Each test then runs thousands of times, so one that asks the same of
// very much text asks it of less: `quick` in a test says how much.
export default mergeConfig(config, defineConfig({ test: { env: { LUNARLIGHT_QUICK: '1' } } }));
