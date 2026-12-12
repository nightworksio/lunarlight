// Imports every package under Node as one that installed it would: by its name and by each path its
// `exports` names, from what `types` built. The tests run the source, and tsc's output is more than
// the source with its types taken out, so this is what holds a published package to loading at all.
// Each package is imported in a Node of its own, so that one that fails to load is named by itself
// and by every package that needs it, and by no other.
//
// usage: node tools/loads.ts [component...]
import { execFile } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { promisify } from 'node:util';

import { components } from './files.ts';

const here = join(import.meta.dirname, '..');
const run = promisify(execFile);

/** Imports each name it is handed, one after another, so that the one that fails is told. */
const IMPORTER = 'for (const name of process.argv.slice(1)) { await import(name); }';

/** What a `package.json` says of how the package is imported, as much of it as is read here. */
interface Manifest {
    readonly name: string;
    readonly exports?: unknown;
}

// The components named on the command line, or every one.
const asked = process.argv.slice(2);
const chosen = components.filter((one) => asked.length === 0 || asked.includes(one));
// Imported side by side, and told in the order they were named.
const outcomes = await Promise.all(chosen.map(loaded));
for (const [at, component] of chosen.entries()) {
    const outcome = outcomes[at];
    if (outcome === undefined || outcome.failed !== undefined) {
        console.error(`loads ${component}: no\n${outcome?.failed ?? 'not imported'}`);
        process.exitCode = 1;
    } else {
        console.log(`loads ${component}: ${outcome.names.join(', ')}`);
    }
}

/** Whether `component`'s package loads by every name it exports, and why where it does not. */
async function loaded(component: string): Promise<{ names: string[]; failed?: string }> {
    const directory = join(here, component);
    const manifest = JSON.parse(readFileSync(join(directory, 'package.json'), 'utf8')) as Manifest;
    let names: string[];
    try {
        names = exported(manifest);
    } catch (error) {
        return { names: [], failed: String(error) };
    }
    try {
        // Run inside the package, whose own name it resolves through its `exports`, as Node
        // resolves a package's name from within it.
        await run(process.execPath, ['--input-type=module', '--eval', IMPORTER, ...names], {
            cwd: directory,
        });
        return { names };
    } catch (error) {
        const { stderr } = error as { stderr?: string };
        return { names, failed: stderr === undefined || stderr === '' ? String(error) : stderr };
    }
}

/**
 * The names `manifest` is imported by: its own for `.`, and its own followed by the path for each
 * other path `exports` names. A pattern names paths that are not listed, so it is refused.
 */
function exported(manifest: Manifest): string[] {
    const { exports } = manifest;
    if (exports === undefined) {
        throw new Error(`${manifest.name} names no exports`);
    }
    const paths =
        typeof exports === 'object' &&
        exports !== null &&
        !Array.isArray(exports) &&
        Object.keys(exports).some((key) => key.startsWith('.'))
            ? Object.keys(exports)
            : ['.'];
    return paths.map((path) => {
        if (path.includes('*')) {
            throw new Error(
                `${manifest.name} exports the pattern ${path}, whose paths are unknown`,
            );
        }
        return path === '.' ? manifest.name : `${manifest.name}${path.slice(1)}`;
    });
}
