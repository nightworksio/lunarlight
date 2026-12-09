import { defineConfig, mergeConfig } from 'vitest/config';

import config from './vitest.config.js';

// What is run for every mutant. Each test then runs thousands of times, so one that asks the same of
// very much text asks it of less: `quick` in a test says how much.
const mutants = mergeConfig(config, defineConfig({ test: { env: { LUNARLIGHT_QUICK: '1' } } }));

// The tests of what Stryker mutates: each package's, and those of the vectors' runner. The other
// tools' tests read the packages' source as it is written, and the source in Stryker's sandbox is
// its instrumented copy, so they are the plain run's alone. The list is set rather than merged,
// since a merge would add it to the plain run's.
mutants.test.include = ['*/test/**/*.test.ts', 'tools/vectors.test.ts'];

export default mutants;
