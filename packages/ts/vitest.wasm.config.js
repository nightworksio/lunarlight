import { defineConfig } from 'vitest/config';

import config from './vitest.config.js';

// The runs of the packages' vectors through the wasm module, which a package's `vectors` script makes
// after it builds the module. They need the build, so the suite leaves them out, and its coverage is
// had without them: each package tests what it hands the module with a module of its own making.
export default defineConfig({
    ...config,
    test: { ...config.test, include: ['*/test/**/*.wasm.ts'], coverage: { enabled: false } },
});
