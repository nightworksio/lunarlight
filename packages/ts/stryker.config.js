/** @type {import('@stryker-mutator/api/core').PartialStrykerOptions} */
export default {
    packageManager: 'pnpm',
    plugins: ['@stryker-mutator/vitest-runner', '@stryker-mutator/typescript-checker'],
    testRunner: 'vitest',
    vitest: { configFile: 'vitest.mutants.config.js' },
    checkers: ['typescript'],
    tsconfigFile: 'tsconfig.json',
    mutate: ['*/src/**/*.ts', 'tools/vectors.ts'],
    // No mutant may survive. One that cannot change an answer is named beside it, with the
    // reason, by a `Stryker disable next-line` comment.
    thresholds: { high: 100, low: 100, break: 100 },
    // Each of them runs a type checker and a test runner, which is most of a machine.
    concurrency: 2,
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
