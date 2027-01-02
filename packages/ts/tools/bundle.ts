// Builds one of the packages an application installs whole, `@nightworksio/lunarlight-<bundle>`:
// the packages its entries in `bindings/wasm/<bundle>/src` name, bundled with every package they
// depend on, their declarations, and the wasm module built for it with its glue, so that it needs
// no Rust, no checkout of Lunarlight and no other package. `auth` is the one a sign-in service
// installs (ADR-0015), and `web` the one that reads what the web sends an application and pushes to
// its browsers. `bindings/wasm/bundle.sh` builds the module and calls this.
//
// usage: node tools/bundle.ts <bundle> <directory wasm-bindgen wrote> <directory to write the package to> [version]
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

import { byUnits } from '../shared/src/index.ts';
import { repository } from './repository.ts';

const [bundle, given, written, version] = process.argv.slice(2);
if (
    bundle === undefined ||
    !/^[a-z]+$/.test(bundle) ||
    given === undefined ||
    written === undefined
) {
    throw new TypeError('usage: node tools/bundle.ts <bundle> <directory> <directory> [version]');
}
const built = resolve(given);
const out = resolve(written);
// The declarations are written from the repository's root, which holds the entries while they are
// written too.
const within = relative(repository, out).split(sep);
if (within[0] === undefined || within[0] === '..' || within[0] === '') {
    throw new TypeError(`${out} is not inside the repository, under a directory of its own`);
}
const source = join(repository, 'bindings/wasm', bundle);
const packages = join(repository, 'packages/ts');
/**
 * The packages, by their name after `@nightworksio/lunarlight-`, read from their source, and an
 * entry of one below its name, such as openid's `/token`, from the source of that entry.
 */
const PACKAGE = /^@nightworksio\/lunarlight-([a-z0-9-]+)(?:\/([a-z0-9-]+))?$/;

/** The source of the package `name`, or of its entry `entry`, as {@link PACKAGE} reads them. */
function sourceOf(name: string, entry: string | undefined): string {
    return join(packages, name, 'src', `${entry ?? 'index'}.ts`);
}

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

// The entries beside the glue, as they are shipped, so each imports `./engines.js` as it will.
const stage = join(out, '.stage');
const staged = join(stage, bundle);
cpSync(join(source, 'src'), staged, { recursive: true });
for (const file of ['engines.js', 'engines.d.ts']) {
    cpSync(join(built, file), join(staged, file));
}
// Each is an ES module, as the package that ships them is.
writeFileSync(join(staged, 'package.json'), '{ "type": "module" }\n');

// The code: both entries, and one chunk of what they share, with the glue and the module beside
// them. Every package is read from its source, as its tests read it.
await build({
    entryPoints: [join(staged, 'node.ts'), join(staged, 'workers.ts')],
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
                bundler.onResolve({ filter: PACKAGE }, ({ path }) => {
                    const [, name = '', entry] = PACKAGE.exec(path) ?? [];
                    return { path: sourceOf(name, entry) };
                });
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
            paths: {
                '@nightworksio/lunarlight-openid/token': [sourceOf('openid', 'token')],
                '@nightworksio/lunarlight-*': [sourceOf('*', undefined)],
            },
        },
        include: [],
        files: ['node.ts', 'workers.ts', 'wasm.d.ts'].map((file) => join(staged, file)),
    }),
);
execFileSync(join(packages, 'node_modules/.bin/tsc'), ['-p', config], { stdio: 'inherit' });
// The declarations of the entries and of every file they are written in, at the root of `types/`,
// where the manifest names the entries'.
const entries = join(types, relative(repository, staged));
for (const file of readdirSync(entries).filter((name) => name.endsWith('.d.ts'))) {
    const text = readFileSync(join(entries, file), 'utf8');
    writeFileSync(join(types, file), text.replace(/(["'])\.\/engines\.js\1/g, "'../engines.js'"));
}
rmSync(join(types, within[0]), { recursive: true, force: true });
rmSync(stage, { recursive: true, force: true });
for (const file of walk(types)) {
    // In either quote: an entry is written as its formatter leaves it.
    const text = readFileSync(file, 'utf8').replace(
        /(from |import\()["']@nightworksio\/lunarlight-([a-z0-9-]+)(?:\/([a-z0-9-]+))?["']/g,
        (_, before: string, name: string, entry = 'index') => {
            const named = join(types, 'packages/ts', name, 'src', `${entry}.ts`);
            return `${before}'${local(dirname(file), named)}'`;
        },
    );
    writeFileSync(file, text);
}

// What a package is: its manifest, its README, the licences and the notice, and the sums of every
// file it ships.
const manifest = JSON.parse(readFileSync(join(source, 'package.json'), 'utf8')) as Record<
    string,
    unknown
>;
writeFileSync(
    join(out, 'package.json'),
    `${JSON.stringify({ ...manifest, version: version ?? manifest['version'] }, null, 2)}\n`,
);
cpSync(join(source, 'README.md'), join(out, 'README.md'));
for (const file of ['LICENSE-APACHE', 'LICENSE-MIT', 'NOTICE.md']) {
    cpSync(join(repository, file), join(out, file));
}
// The notices of the crates in the module, which bundle.sh writes beside it.
cpSync(join(built, 'NOTICE-THIRD-PARTY.txt'), join(out, 'NOTICE-THIRD-PARTY.txt'));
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
