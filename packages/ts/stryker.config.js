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
    // A mutant that reads without end, as one of a bound's count can, fills the heap of the worker
    // the tests run in, which takes the test runner down with it: vitest's threads report a worker's
    // death twice, and the second report crashes the runner, which Stryker starts again and runs the
    // mutant in twice more. A worker thread takes the bound of its runner's heap, and 2 GiB, half of
    // what a runner of CI takes otherwise, fills in about half the time. A test that needs more fails
    // the first run, which says so.
    testRunnerNodeArgs: ['--max-old-space-size=2048'],
    // The first run takes every test of every package, instrumented: some twenty minutes on a
    // workstation, past Stryker's own five. A test that never ends still fails it, by its own time
    // (vitest.config.js).
    dryRunTimeoutMinutes: 60,
    // The report is what CI reads the mutants that timed out from, which it runs again alone
    // (kit-stryker.sh): a timeout on a busy runner is not yet a catch.
    reporters: ['clear-text', 'progress-append-only', 'json'],
    jsonReporter: { fileName: 'reports/mutation/mutation.json' },
    clearTextReporter: {
        logTests: false,
        reportTests: false,
        allowColor: false,
        reportScoreTable: false,
    },
    ignorePatterns: ['coverage', 'dist'],
    tempDirName: '.stryker-tmp',
};
