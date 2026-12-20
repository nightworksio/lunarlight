// The package in Cloudflare Workers: the module imported as a WebAssembly.Module, which the Worker's
// bundler uploads beside the script, since a Worker compiles no module from bytes at run time.

import * as glue from './engines.js';
import wasm from './engines_bg.wasm';
import { requireExports } from './index.ts';

export * from './index.ts';

let started: Promise<void> | undefined;

/**
 * Starts the module that ships beside the package and requires it of every package of sign-in, once
 * for as long as the isolate lives; later calls answer the first. Rejects with a `ModuleRequired`
 * where a package refuses it.
 */
export function requireModule(): Promise<void> {
    started ??= (async () => {
        glue.initSync({ module: wasm });
        await requireExports(glue);
    })();
    return started;
}
