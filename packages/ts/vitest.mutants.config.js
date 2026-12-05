import { configDefaults, defineConfig, mergeConfig } from 'vitest/config';

import config from './vitest.config.js';

// What is run for every mutant. A test that asks the same of very much text would take days, and
// a mutant it alone would notice is noticed by a smaller one, or that one is missing.
export default mergeConfig(
    config,
    defineConfig({ test: { exclude: [...configDefaults.exclude, '**/*.slow.test.ts'] } }),
);
