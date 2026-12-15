// Runs the vectors of every package inside workerd, the runtime of Cloudflare Workers, without
// the Node built-ins a Worker may ask for. A package of a component that has no vectors, or whose
// vectors name files, names the cases it runs there in `test/workerd.ts`, and answers them in
// `test/answer.ts` as the others do, with what a refusal names beside its kind from the `places`
// that module exports, where it exports one, as its tests do.
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { build } from 'esbuild';

import { components, entriesOf, repository, vectorsOf } from './files.ts';
import { sent, type Vector } from './vectors.ts';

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

const here = join(import.meta.dirname, '..');

/**
 * The source of every entry of every package, by what it is imported as: a package that depends on
 * another runs with its source, as its tests do, through any subpath that package exports as well
 * as its `.`.
 */
const sources = new Map(
    components.flatMap((one) =>
        entriesOf(one).map(([path, source]): [string, string] => [
            `@nightworksio/lunarlight-${one}${path}`,
            join(here, source),
        ]),
    ),
);

// The components named on the command line, or every one.
const asked = process.argv.slice(2);
const chosen = components.filter((one) => asked.length === 0 || asked.includes(one));
// Bundled side by side. The workers run one after another, so that what each prints stays together
// and no two hold workerd's memory at once.
const bundles = await Promise.all(chosen.map(bundled));
for (const [at, component] of chosen.entries()) {
    const worker = new Miniflare({
        modules: [{ type: 'ESModule', path: 'worker.js', contents: bundles[at] }],
        compatibilityDate: '2026-07-01',
    });
    const vectors = await casesOf(component);
    try {
        const response = await worker.dispatchFetch('https://vectors.example/', {
            method: 'POST',
            body: sent(vectors),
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

/** A Worker that answers the vectors it is sent with the answers of `component`'s package. */
async function bundled(component: string): Promise<string | undefined> {
    const bundle = await build({
        stdin: {
            contents: `
                import * as runner from './${component}/test/answer.ts';
                import { failures, received } from './tools/vectors.ts';
                export default {
                    async fetch(request) {
                        const vectors = received(await request.text());
                        // Read by name, so that a module without it bundles without a warning.
                        const places = Reflect.get(runner, 'places');
                        return Response.json(await failures(vectors, runner.answer, places));
                    },
                };`,
            resolveDir: here,
        },
        bundle: true,
        format: 'esm',
        platform: 'neutral',
        // Each entry is resolved by its whole name: esbuild's `alias` of a package's name would put a
        // subpath of it below the file the name is aliased to.
        plugins: [
            {
                name: 'sources',
                setup(built) {
                    built.onResolve({ filter: /^@nightworksio\/lunarlight-/ }, ({ path }) => {
                        const source = sources.get(path);
                        return source === undefined ? undefined : { path: source };
                    });
                },
            },
        ],
        write: false,
    });
    return bundle.outputFiles[0]?.text;
}

/**
 * The cases its package names for `component` in `test/workerd.ts`, or its vectors. A package names
 * them where it has no vectors, or where a vector names a file that a Worker cannot read.
 */
async function casesOf(component: string): Promise<Vector[]> {
    const named = join(here, component, 'test/workerd.ts');
    if (!existsSync(named)) {
        return vectorsOf(component);
    }
    const given = (await import(pathToFileURL(named).href)) as { cases: () => Vector[] };
    return given.cases();
}
