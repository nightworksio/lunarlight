// Builds `@nightworksio/lunarlight-auth`, the one package a sign-in service installs: the packages
// of sign-in bundled with every package they depend on, their declarations, and the wasm module
// built with `auth` with its glue, so that it needs no Rust, no checkout of Lunarlight and no other
// package. `bindings/wasm/auth.sh` builds the module and calls this.
//
// usage: node tools/auth.ts <directory wasm-bindgen wrote> <directory to write the package to> [version]
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import {
    cpSync,
    mkdirSync,
    readFileSync,
    readdirSync,
    rmSync,
    statSync,
    writeFileSync,
} from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';

import { build } from 'esbuild';

import { byUnits } from '../bytes/src/index.ts';
import { repository } from './repository.ts';

const [given, written, version] = process.argv.slice(2);
if (given === undefined || written === undefined) {
    throw new TypeError('usage: node tools/auth.ts <directory> <directory> [version]');
}
const built = resolve(given);
const out = resolve(written);
// The declarations are written from the repository's root, which holds the entries while they are
// written too.
const within = relative(repository, out).split(sep);
if (within[0] === undefined || within[0] === '..' || within[0] === '') {
    throw new TypeError(`${out} is not inside the repository, under a directory of its own`);
}
const source = join(repository, 'bindings/wasm/auth');
const packages = join(repository, 'packages/ts');
/** The packages, by their name after `@nightworksio/lunarlight-`, read from their source. */
const PACKAGE = /^@nightworksio\/lunarlight-([a-z0-9-]+)$/;

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

// The entries beside the glue, as they are shipped, so each imports `./engines.js` as it will.
const stage = join(out, '.stage');
cpSync(join(source, 'src'), join(stage, 'auth'), { recursive: true });
for (const file of ['engines.js', 'engines.d.ts']) {
    cpSync(join(built, file), join(stage, 'auth', file));
}
// Each is an ES module, as the package that ships them is.
writeFileSync(join(stage, 'auth/package.json'), '{ "type": "module" }\n');

// The code: both entries, and one chunk of what they share, with the glue and the module beside
// them. Every package is read from its source, as its tests read it.
await build({
    entryPoints: [join(stage, 'auth/node.ts'), join(stage, 'auth/workers.ts')],
    outdir: out,
    bundle: true,
    splitting: true,
    format: 'esm',
    platform: 'neutral',
    target: 'es2023',
    chunkNames: 'shared',
    external: ['./engines.js', './engines_bg.wasm', 'node:*'],
    legalComments: 'none',
    plugins: [
        {
            name: 'packages',
            setup(bundler) {
                bundler.onResolve({ filter: PACKAGE }, ({ path }) => ({
                    path: join(packages, path.replace(PACKAGE, '$1'), 'src/index.ts'),
                }));
            },
        },
    ],
});
for (const file of ['engines.js', 'engines.d.ts', 'engines_bg.wasm']) {
    cpSync(join(built, file), join(out, file));
}

// The declarations: each package's under `types/`, the entries' beside them, every name of a package
// written as the path to its declarations, so nothing is looked up by name.
const types = join(out, 'types');
const config = join(stage, 'tsconfig.json');
writeFileSync(
    config,
    JSON.stringify({
        extends: join(packages, 'tsconfig.json'),
        compilerOptions: {
            noEmit: false,
            emitDeclarationOnly: true,
            declaration: true,
            rootDir: repository,
            outDir: types,
            typeRoots: [join(packages, 'node_modules/@types')],
            paths: { '@nightworksio/lunarlight-*': [join(packages, '*/src/index.ts')] },
        },
        include: [],
        files: ['auth/node.ts', 'auth/workers.ts', 'auth/wasm.d.ts'].map((file) =>
            join(stage, file),
        ),
    }),
);
execFileSync(join(packages, 'node_modules/.bin/tsc'), ['-p', config], { stdio: 'inherit' });
// The entries' declarations, at the root of `types/`, where the manifest names them.
const entries = join(types, relative(repository, join(stage, 'auth')));
for (const name of ['index', 'node', 'workers']) {
    const text = readFileSync(join(entries, `${name}.d.ts`), 'utf8');
    writeFileSync(
        join(types, `${name}.d.ts`),
        text.replaceAll("'./engines.js'", "'../engines.js'"),
    );
}
rmSync(join(types, within[0]), { recursive: true, force: true });
rmSync(stage, { recursive: true, force: true });
for (const file of walk(types)) {
    const text = readFileSync(file, 'utf8').replace(
        /(from |import\()'@nightworksio\/lunarlight-([a-z0-9-]+)'/g,
        (_, before: string, name: string) =>
            `${before}'${local(dirname(file), join(types, 'packages/ts', name, 'src/index.ts'))}'`,
    );
    writeFileSync(file, text);
}

// What a package is: its manifest, its README, and the sums of every file it ships.
const manifest = JSON.parse(readFileSync(join(source, 'package.json'), 'utf8')) as Record<
    string,
    unknown
>;
writeFileSync(
    join(out, 'package.json'),
    `${JSON.stringify({ ...manifest, version: version ?? manifest['version'] }, null, 2)}\n`,
);
cpSync(join(source, 'README.md'), join(out, 'README.md'));
const sums = walk(out)
    .map((file) => relative(out, file).split(sep).join('/'))
    .sort(byUnits)
    .map((file) => `${sha256(join(out, file))}  ${file}`);
writeFileSync(join(out, 'SHA256SUMS'), `${sums.join('\n')}\n`);

/** Every file under `directory`, at every depth. */
function walk(directory: string): string[] {
    return readdirSync(directory).flatMap((name) => {
        const path = join(directory, name);
        return statSync(path).isDirectory() ? walk(path) : [path];
    });
}

/** The path from `from` to `to`, as an import names it. */
function local(from: string, to: string): string {
    const path = relative(from, to).split(sep).join('/');
    return path.startsWith('.') ? path : `./${path}`;
}

/** The SHA-256 of the file at `path`, in hex. */
function sha256(path: string): string {
    return createHash('sha256').update(readFileSync(path)).digest('hex');
}
