// Runs the vectors of every package inside workerd, the runtime of Cloudflare Workers, without
// the Node built-ins a Worker may ask for.
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { join } from 'node:path';

import { build } from 'esbuild';

import { components, repository, vectorsOf } from './files.ts';

interface Worker {
    dispatchFetch(url: string, init: { method: string; body: string }): Promise<Response>;
    dispose(): Promise<void>;
}

const miniflare = execFileSync(join(repository, '.github/scripts/miniflare.sh'), {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
}).trim();
const { Miniflare } = createRequire(join(miniflare, 'from.js'))('miniflare') as {
    Miniflare: new (options: object) => Worker;
};

for (const component of components) {
    const bundle = await build({
        stdin: {
            contents: `
                import { answer } from './${component}/test/answer.ts';
                import { failures } from './tools/vectors.ts';
                export default {
                    async fetch(request) {
                        return Response.json(await failures(await request.json(), answer));
                    },
                };`,
            resolveDir: join(import.meta.dirname, '..'),
        },
        bundle: true,
        format: 'esm',
        platform: 'neutral',
        write: false,
    });
    const worker = new Miniflare({
        modules: [{ type: 'ESModule', path: 'worker.js', contents: bundle.outputFiles[0]?.text }],
        compatibilityDate: '2026-07-01',
    });
    const vectors = vectorsOf(component);
    try {
        const response = await worker.dispatchFetch('https://vectors.example/', {
            method: 'POST',
            body: JSON.stringify(vectors),
        });
        const failed = (await response.json()) as string[];
        console.log(`workerd ${component}: ${vectors.length - failed.length} of ${vectors.length}`);
        if (failed.length > 0) {
            console.error(failed.join('\n'));
            process.exitCode = 1;
        }
    } finally {
        await worker.dispose();
    }
}
