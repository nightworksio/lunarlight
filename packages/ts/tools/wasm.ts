// Runs the vectors of one engine through a build of the wasm module, in Node, and inside workerd
// where Miniflare is given, and shows that the package of every other engine refuses that build,
// which was made without its engine. `bindings/wasm/vectors.sh` builds the module and calls this.
//
// usage: node tools/wasm.ts <engine> <directory wasm-bindgen wrote> [--workerd <miniflare>]
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { build } from 'esbuild';

import { ENGINES, type Engine, type Engines, answering, placesOf } from './engines.ts';
import { repository, vectorsOf } from './files.ts';
import { type Vector, failures, text } from './vectors.ts';

interface Worker {
    dispatchFetch(url: string, init: { method: string; body: string }): Promise<Response>;
    dispose(): Promise<void>;
}

const [engine, given, flag, miniflare] = process.argv.slice(2);
if (!(ENGINES as readonly unknown[]).includes(engine) || given === undefined) {
    throw new TypeError(`usage: node tools/wasm.ts <${ENGINES.join('|')}> <directory>`);
}
const name = engine as Engine;
const directory = resolve(given);

const glue = (await import(pathToFileURL(join(directory, 'engines.js')).href)) as Engines & {
    initSync(options: { module: BufferSource }): unknown;
};
glue.initSync({ module: readFileSync(join(directory, 'engines_bg.wasm')) });
const vectors = carried(held(name));
report('node', await failures(vectors, answering(name, glue), placesOf(name)));
await refusedByTheOthers();

if (flag === '--workerd' && miniflare !== undefined) {
    report('workerd', await inWorkerd(miniflare));
}

/**
 * The vectors of `engine`, each with what it reads. A statement vector names a file beside it,
 * which is handed in as its bytes, since a Worker reads no file; one about options alone names none.
 */
function held(engine: Engine): Vector[] {
    const all = vectorsOf(engine);
    if (engine !== 'statement') {
        return all;
    }
    const root = join(repository, 'vectors/statement');
    return all.map((vector) => {
        const {
            path,
            input: { file, ...input },
            expect,
        } = vector;
        return file === undefined
            ? vector
            : {
                  path,
                  expect,
                  input: {
                      ...input,
                      bytes: readFileSync(join(root, dirname(path), text(file))).toString('base64'),
                  },
              };
    });
}

/**
 * The vectors of a part of the engine the build carries. A build may leave out a part, as one with
 * `webhook` and without `webhook-id-token` leaves out the check of an ID token and of the Bot
 * Framework's, and the package answers that part with its own code: its cases are passed over
 * here, and the build with the part answers them. The cases of signing are passed over by every build here: the webhook package's own
 * vectors sign each through the build with `webhook-sign`.
 */
function carried(all: Vector[]): Vector[] {
    const apart: readonly (readonly [string, string])[] = [
        ...(glue.checkBotFramework === undefined
            ? ([
                  ['id_token', 'webhook-id-token, which the build leaves out'],
                  ['bot_framework', 'webhook-id-token, which the build leaves out'],
                  ['endorsement', 'webhook-id-token, which the build leaves out'],
              ] as const)
            : []),
        ['sign', 'signing, which the webhook package signs through webhook-sign'],
    ];
    return apart.reduce((kept, [key, why]) => {
        const left = kept.filter((vector) => !(key in vector.input));
        if (left.length < kept.length) {
            console.log(`wasm ${name}: passes over ${kept.length - left.length} cases of ${why}`);
        }
        return left;
    }, all);
}

async function inWorkerd(from: string): Promise<string[]> {
    const { Miniflare } = createRequire(join(from, 'from.js'))('miniflare') as {
        Miniflare: new (options: object) => Worker;
    };
    const bundle = await build({
        stdin: {
            contents: `
                import { answering, placesOf } from './engines.ts';
                import { failures } from './vectors.ts';
                import * as glue from ${JSON.stringify(join(directory, 'engines.js'))};
                import module from './engines.wasm';
                glue.initSync({ module });
                export default {
                    async fetch(request) {
                        const vectors = await request.json();
                        const engine = ${JSON.stringify(name)};
                        return Response.json(await failures(vectors, answering(engine, glue), placesOf(engine)));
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

/** What a package says of the module it is given. */
interface Package {
    useWasm(given: unknown): Promise<boolean>;
    whyNot(): string | undefined;
}

/**
 * A variant of the module carries some engines, and the package of an engine it was built without
 * has to see that and keep its own code, rather than call into a module that cannot answer it. An
 * engine the build carries beside this one, as one with `webhook-id-token` carries openid, is the
 * build's too, and its package takes it.
 */
async function refusedByTheOthers(): Promise<void> {
    const carries = Object.keys(JSON.parse(glue.versions?.() ?? '{}') as object);
    for (const other of ENGINES.filter((engine) => !carries.includes(engine))) {
        const entry = join(import.meta.dirname, '..', other, 'src/index.ts');
        const given = (await import(pathToFileURL(entry).href)) as Package;
        const taken = await given.useWasm(glue);
        const why = given.whyNot();
        if (taken || why === undefined) {
            console.error(
                `wasm ${name}: the ${other} package took a module built without ${other}`,
            );
            process.exitCode = 1;
        } else {
            console.log(`wasm ${name}: the ${other} package refuses it: ${why}`);
        }
    }
}

function report(where: string, failed: readonly string[]): void {
    console.log(`wasm ${name} in ${where}: ${vectors.length - failed.length} of ${vectors.length}`);
    if (failed.length > 0) {
        console.error(failed.join('\n'));
        process.exitCode = 1;
    }
}
