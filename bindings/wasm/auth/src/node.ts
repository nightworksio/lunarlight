// The package in Node: the module read from beside it, from the disk.

import { readFile } from "node:fs/promises";

import * as glue from "./engines.js";
import { requireExports } from "./index.ts";

export * from "./index.ts";

let started: Promise<void> | undefined;

/**
 * Starts the module that ships beside the package and requires it of every package of sign-in, once
 * for as long as the process runs; later calls answer the first. Rejects with a `ModuleRequired`
 * where a package refuses it.
 */
export function requireModule(): Promise<void> {
    started ??= (async () => {
        glue.initSync({
            module: await readFile(
                new URL("./engines_bg.wasm", import.meta.url),
            ),
        });
        await requireExports(glue);
    })();
    return started;
}
