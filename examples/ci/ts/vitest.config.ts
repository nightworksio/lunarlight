// The suite, and the source its coverage counts: src alone, so the vector
// runner, which the vectors tier starts and no test runs, is not counted.
import { defineConfig } from 'vitest/config';

export default defineConfig({
    test: {
        include: ['test/**/*.test.ts'],
        coverage: { provider: 'v8', include: ['src/**/*.ts'] },
    },
});
