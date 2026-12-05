import { defineConfig } from 'vitest/config';

export default defineConfig({
    test: {
        // A busy machine is no failure. A test that never ends still is one.
        testTimeout: 120_000,
        include: ['*/test/**/*.test.ts', 'tools/*.test.ts'],
        coverage: {
            include: ['*/src/**/*.ts', 'tools/vectors.ts'],
            thresholds: { 100: true },
        },
    },
});
