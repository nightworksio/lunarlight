import { fileURLToPath } from 'node:url';

import { defineConfig } from 'vitest/config';

export default defineConfig({
    // A package that depends on another is tested against its source, as tsconfig.json says.
    resolve: {
        alias: [
            {
                find: /^@nightworksio\/lunarlight-(.*)$/,
                replacement: fileURLToPath(new URL('./$1/src/index.ts', import.meta.url)),
            },
        ],
    },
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
