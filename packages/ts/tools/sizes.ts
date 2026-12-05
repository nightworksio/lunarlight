// What each package adds to a bundle, minified and gzipped, against what it may add.
import { gzipSync } from 'node:zlib';
import { join } from 'node:path';

import { build } from 'esbuild';

import { components } from './files.ts';

/** In bytes. A budget is raised on purpose, in the change that needs it. */
const BUDGETS: Readonly<Record<string, number>> = { redact: 12_000, webhook: 6_000 };

for (const component of components) {
    const bundle = await build({
        entryPoints: [join(import.meta.dirname, '..', component, 'src/index.ts')],
        bundle: true,
        minify: true,
        format: 'esm',
        platform: 'neutral',
        write: false,
    });
    const size = gzipSync(bundle.outputFiles[0]?.contents ?? '').length;
    const budget = BUDGETS[component] ?? 0;
    console.log(`${component}: ${size} bytes gzipped, of ${budget}`);
    if (size > budget) {
        process.exitCode = 1;
    }
}
