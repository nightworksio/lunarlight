/** @type {import('@stryker-mutator/api/core').PartialStrykerOptions} */
export default {
    packageManager: 'pnpm',
    plugins: ['@stryker-mutator/vitest-runner', '@stryker-mutator/typescript-checker'],
    testRunner: 'vitest',
    vitest: { configFile: 'vitest.mutants.config.js' },
    checkers: ['typescript'],
    tsconfigFile: 'tsconfig.json',
    mutate: ['*/src/**/*.ts', 'tools/vectors.ts'],
    // No mutant may survive, and none is passed over, by a comment or here: one no test can kill
    // is written out of the code (tools/mutants.test.ts).
    thresholds: { high: 100, low: 100, break: 100 },
    // Each of them runs a type checker and a test runner, which is most of a machine.
    concurrency: 2,
    // The first run takes every test of every package, instrumented: some twenty minutes on a
    // workstation, past Stryker's own five. A test that never ends still fails it, by its own time
    // (vitest.config.js).
    dryRunTimeoutMinutes: 60,
    reporters: ['clear-text', 'progress-append-only'],
    clearTextReporter: {
        logTests: false,
        reportTests: false,
        allowColor: false,
        reportScoreTable: false,
    },
    ignorePatterns: ['coverage', 'dist'],
    tempDirName: '.stryker-tmp',
};
