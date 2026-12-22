// Checks a package `bindings/wasm/bundle.sh` built, `@nightworksio/lunarlight-<bundle>`, as an
// application that installs it meets it: by its name, through the manifest's entry for the runtime,
// with nothing of this repository beside it.
//
// The checks are `bindings/wasm/<bundle>/test/checks.ts`. They are read against the package's
// declarations, every one of which is checked too, as Node resolves them and as a Worker's bundler
// does; then run in Node, which reads the module from the disk; and, where Miniflare is given, inside
// workerd, bundled as a Worker's bundler bundles them, the module uploaded beside the script.
//
// usage: node tools/bundled.ts <bundle> [--workerd <miniflare>]
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { build } from 'esbuild';

import { repository } from './repository.ts';

interface Worker {
    dispatchFetch(url: string): Promise<Response>;
    dispose(): Promise<void>;
}

type Checks = Readonly<Record<string, () => Promise<void> | void>>;

const [bundle, flag, miniflare] = process.argv.slice(2);
if (bundle === undefined || !/^[a-z]+$/.test(bundle)) {
    throw new TypeError('usage: node tools/bundled.ts <bundle> [--workerd <miniflare>]');
}
const name = `@nightworksio/lunarlight-${bundle}`;
const built = join(repository, 'target', `lunarlight-${bundle}`);
const packages = join(repository, 'packages/ts');

// A directory of its own that holds the package as an installer leaves it, and the checks: what
// they import by the package's name is found there and nowhere else.
const at = join(repository, 'target', `lunarlight-${bundle}-checks`);
rmSync(at, { recursive: true, force: true });
mkdirSync(join(at, 'node_modules/@nightworksio'), { recursive: true });
symlinkSync(built, join(at, 'node_modules', name), 'dir');
cpSync(join(repository, 'bindings/wasm', bundle, 'test/checks.ts'), join(at, 'checks.ts'));
writeFileSync(join(at, 'package.json'), '{ "type": "module" }\n');

// The declarations, every file of them, as each kind of reader resolves the package: Node, by the
// manifest's `node` entry, and a bundler for Workers, by its `workerd` one.
const readers = {
    node: { module: 'NodeNext' },
    workerd: { module: 'ESNext', moduleResolution: 'Bundler', customConditions: ['workerd'] },
};
for (const [reader, options] of Object.entries(readers)) {
    const config = join(at, `tsconfig.${reader}.json`);
    writeFileSync(
        config,
        JSON.stringify({
            compilerOptions: {
                target: 'ES2023',
                lib: ['ES2023', 'WebWorker', 'WebWorker.Iterable'],
                types: [],
                strict: true,
                exactOptionalPropertyTypes: true,
                noUncheckedIndexedAccess: true,
                allowImportingTsExtensions: true,
                skipLibCheck: false,
                noEmit: true,
                ...options,
            },
            files: ['checks.ts'],
        }),
    );
    execFileSync(join(packages, 'node_modules/.bin/tsc'), ['-p', config], { stdio: 'inherit' });
    console.log(`bundled ${bundle}: its declarations are whole, read as ${reader} reads them`);
}

const { checks } = (await import(pathToFileURL(join(at, 'checks.ts')).href)) as { checks: Checks };
const total = Object.keys(checks).length;
report('node', await failures(checks));

if (flag === '--workerd' && miniflare !== undefined) {
    report('workerd', await inWorkerd(miniflare));
}

/** What each check that failed says, by its name. */
async function failures(all: Checks): Promise<string[]> {
    const failed: string[] = [];
    for (const [what, check] of Object.entries(all)) {
        try {
            await check();
        } catch (error) {
            failed.push(`${what}: ${String(error)}`);
        }
    }
    return failed;
}

async function inWorkerd(from: string): Promise<string[]> {
    const { Miniflare } = createRequire(join(from, 'from.js'))('miniflare') as {
        Miniflare: new (options: object) => Worker;
    };
    // As a Worker's bundler reads the package: its `workerd` entry, the module left beside the
    // script under its own name.
    const bundled = await build({
        stdin: {
            contents: `
                import { checks } from './checks.ts';
                export default {
                    async fetch() {
                        const failed = [];
                        for (const [what, check] of Object.entries(checks)) {
                            try {
                                await check();
                            } catch (error) {
                                failed.push(what + ': ' + String(error));
                            }
                        }
                        return Response.json(failed);
                    },
                };`,
            resolveDir: at,
        },
        bundle: true,
        format: 'esm',
        platform: 'neutral',
        conditions: ['workerd', 'worker'],
        write: false,
        plugins: [
            {
                name: 'module',
                setup(bundler) {
                    bundler.onResolve({ filter: /\.wasm$/ }, () => ({
                        path: './engines_bg.wasm',
                        external: true,
                    }));
                },
            },
        ],
    });
    const worker = new Miniflare({
        modules: [
            { type: 'ESModule', path: 'worker.js', contents: bundled.outputFiles[0]?.text },
            {
                type: 'CompiledWasm',
                path: 'engines_bg.wasm',
                contents: readFileSync(join(built, 'engines_bg.wasm')),
            },
        ],
        compatibilityDate: '2026-07-01',
    });
    try {
        const response = await worker.dispatchFetch('https://checks.example/');
        return (await response.json()) as string[];
    } finally {
        await worker.dispose();
    }
}

function report(host: string, failed: string[]): void {
    console.log(`bundled ${bundle} in ${host}: ${total - failed.length} of ${total}`);
    if (failed.length > 0) {
        console.error(failed.join('\n'));
        process.exitCode = 1;
    }
}
