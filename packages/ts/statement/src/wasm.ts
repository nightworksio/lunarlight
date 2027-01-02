// The wasm module as this package's reader: what the package hands it, and how its answers are read.

import {
    type Exports,
    type RequireWasm,
    type UseWasm,
    type WhyNot,
    handoff,
    through,
} from '@nightworksio/lunarlight-handoff';

import { refusal } from './own/refused.ts';
import type { Options } from './read.ts';
import type { Format, Read } from './statement.ts';

/**
 * The version of this package. A module is used only where it carries the reader at this version,
 * since one of another version may answer otherwise.
 */
export const VERSION = '0.0.0';

/** What this package asks of the module. */
interface Module extends Exports {
    readonly detect: (bytes: Uint8Array) => string | undefined;
    readonly readStatements: (bytes: Uint8Array, options: string) => string;
}

const taken = handoff<Module>('statement', VERSION, ['detect', 'readStatements']);

/**
 * Makes this package read with the wasm module, where it carries the reader at this package's
 * version, and answers whether it does.
 *
 * Give it the module's exports once the module is started, or a promise of them, such as
 * `import('@nightworksio/lunarlight-wasm')`. A module that is missing, not started, built without the
 * reader, of another version or broken off is refused, and this package's own reader, which answers
 * the same, reads until one is given: {@link whyNot} says which of those it was. The call made last
 * decides, whichever settles first. With `required`, it is {@link requireWasm}.
 */
export const useWasm: UseWasm = taken.useWasm;

/**
 * Takes a module as {@link useWasm} does, and from now on requires one: where it is refused, this
 * rejects with a `ModuleRequired`, and so does every later call that finds none in use, so that the
 * package's own code never answers in the module's place, for as long as the package is loaded.
 */
export const requireWasm: RequireWasm = taken.requireWasm;

/** Why no module reads, in words for a log, or nothing where one does. */
export const whyNot: WhyNot = taken.whyNot;

/**
 * The module that reads, or nothing where this package's own reader does. @internal
 *
 * @throws `ModuleRequired` where a module is required and none is in use.
 */
export const handed: () => Module | undefined = taken.module;

/** The format the module finds `bytes` in, or `null` where they are in none. @internal */
export function detectedBy(asked: Module, bytes: Uint8Array): Format | null {
    return (told(asked, () => asked.detect(bytes)) as Format | undefined) ?? null;
}

/** What the module reads of the file `bytes` hold, as `read` says. @internal */
export function readBy(asked: Module, bytes: Uint8Array, options: Options): Read {
    const { format, year, limits } = options;
    // The limits as they were given, so that the module refuses one there is not, as this
    // package's own reader does.
    const written = JSON.stringify({ format, year, limits });
    return JSON.parse(told(asked, () => asked.readStatements(bytes, written))) as Read;
}

/** What `call` asks of `asked`, or this package's own refusal for what the module threw. */
function told<T>(asked: Module, call: () => T): T {
    return through(asked, call, (kind, _english, detail) => refusal(kind, detail));
}
