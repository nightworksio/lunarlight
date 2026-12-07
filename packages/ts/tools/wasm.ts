// Runs the vectors of one engine through a build of the wasm module, in Node, and inside workerd
// where Miniflare is given. `bindings/wasm/vectors.sh` builds the module and calls this.
//
// usage: node tools/wasm.ts <engine> <directory wasm-bindgen wrote> [--workerd <miniflare>]
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { build } from 'esbuild';

import { ENGINES, type Engine, type Engines, answering } from './engines.ts';
import { repository, vectorsOf } from './files.ts';
import { type Vector, failures } from './vectors.ts';

interface Worker {
    dispatchFetch(url: string, init: { method: string; body: string }): Promise<Response>;
    dispose(): Promise<void>;
}

const [engine, given, flag, miniflare] = process.argv.slice(2);
if (!ENGINES.some((known) => known === engine) || given === undefined) {
    throw new TypeError(`usage: node tools/wasm.ts <${ENGINES.join('|')}> <directory>`);
}
const name = engine as Engine;
const directory = resolve(given);
const vectors = held(name);

const glue = (await import(pathToFileURL(join(directory, 'engines.js')).href)) as Engines & {
    initSync(options: { module: BufferSource }): unknown;
};
glue.initSync({ module: readFileSync(join(directory, 'engines_bg.wasm')) });
report('node', await failures(vectors, answering(name, glue)));

if (flag === '--workerd' && miniflare !== undefined) {
    report('workerd', await inWorkerd(miniflare));
}

/**
 * The vectors of `engine`, each with what it reads. A statement vector names a file beside it,
 * which is handed in as its bytes, since a Worker reads no file. The values a redactor learns while
 * the process runs are the TS package's own code over the module's redactor and gate, so those
 * vectors are answered by the package's run through the module and not here, where the module is
 * asked alone.
 */
function held(engine: Engine): Vector[] {
    const all = vectorsOf(engine);
    if (engine === 'redact') {
        return all.filter(({ input }) => !('learned' in input));
    }
    if (engine !== 'statement') {
        return all;
    }
    const root = join(repository, 'vectors/statement');
    return all.map(({ path, input: { file, ...input }, expect }) => ({
        path,
        expect,
        input: {
            ...input,
            bytes: readFileSync(join(root, dirname(path), String(file))).toString('base64'),
        },
    }));
}

async function inWorkerd(from: string): Promise<string[]> {
    const { Miniflare } = createRequire(join(from, 'from.js'))('miniflare') as {
        Miniflare: new (options: object) => Worker;
    };
    const bundle = await build({
        stdin: {
            contents: `
                import { answering } from './engines.ts';
                import { failures } from './vectors.ts';
                import * as glue from ${JSON.stringify(join(directory, 'engines.js'))};
                import module from './engines.wasm';
                glue.initSync({ module });
                export default {
                    async fetch(request) {
                        const vectors = await request.json();
                        return Response.json(await failures(vectors, answering(${JSON.stringify(name)}, glue)));
                    },
                };`,
            resolveDir: import.meta.dirname,
        },
        bundle: true,
        format: 'esm',
        platform: 'neutral',
        external: ['./engines.wasm'],
        write: false,
    });
    const worker = new Miniflare({
        modules: [
            { type: 'ESModule', path: 'worker.js', contents: bundle.outputFiles[0]?.text },
            {
                type: 'CompiledWasm',
                path: 'engines.wasm',
                contents: readFileSync(join(directory, 'engines_bg.wasm')),
            },
        ],
        compatibilityDate: '2026-07-01',
    });
    try {
        const response = await worker.dispatchFetch('https://vectors.example/', {
            method: 'POST',
            body: JSON.stringify(vectors),
        });
        return (await response.json()) as string[];
    } finally {
        await worker.dispose();
    }
}

function report(where: string, failed: readonly string[]): void {
    console.log(`wasm ${name} in ${where}: ${vectors.length - failed.length} of ${vectors.length}`);
    if (failed.length > 0) {
        console.error(failed.join('\n'));
        process.exitCode = 1;
    }
}
