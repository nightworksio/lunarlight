// Detecting and reading a file, which the wasm module does: this package hands it the bytes and the
// options, and reads its answers.

import { handoff, through } from '@nightworksio/lunarlight-handoff';

import type { Format, Kind, Read } from './statement.ts';

/**
 * The version of this package. A module is used only where it carries the reader at this version,
 * since one of another version may answer otherwise.
 */
export const VERSION = '0.0.0';

/**
 * The most a file may hold before it is refused, of each thing the reader counts. Each that is left
 * out is the reader's own, and one that is given is lowered or raised to it.
 */
export interface Ceilings {
    readonly bytes?: number | undefined;
    readonly line?: number | undefined;
    readonly lines?: number | undefined;
    readonly field?: number | undefined;
    readonly entries?: number | undefined;
    readonly depth?: number | undefined;
}

/** How a file is read. */
export interface Options {
    /** The format to read it as. Left out, it is read as the format it is detected to be. */
    readonly format?: Format | undefined;
    /** The year it is read in, which settles a two-digit year: the reader reads no clock. */
    readonly year: number;
    readonly ceilings?: Ceilings | undefined;
}

/**
 * Why a file cannot be read. It says where, by a line or a limit, and never what the file holds.
 */
export class StatementError extends Error {
    override readonly name = 'StatementError';
    /** The name it has in every language. */
    readonly kind: Kind;

    constructor(kind: Kind, message: string) {
        super(message);
        this.kind = kind;
    }
}

/** What this package asks of the module. */
interface Module {
    readonly versions: () => string;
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
 * reader or of another version is refused, and nothing can be read until one is given:
 * {@link whyNot} says which of those it was. The call made last decides, whichever settles first.
 */
export function useWasm(given: unknown): Promise<boolean> {
    return taken.use(given);
}

/** Why no module reads, in words for a log, or nothing where one does. */
export function whyNot(): string | undefined {
    return taken.whyNot();
}

/** The module, which this package cannot read without. */
function reader(): Module {
    const module = taken.module();
    if (module === undefined) {
        throw new Error(
            `a bank statement is read by the wasm module, which this package has no reader in place of: hand it to useWasm first (${String(taken.whyNot())})`,
        );
    }
    return module;
}

/**
 * The format `bytes` are in, or `null` where they are in none. It looks at the start of the file,
 * and does not read the whole of it.
 */
export function detect(bytes: Uint8Array): Format | null {
    return (reader().detect(bytes) as Format | undefined) ?? null;
}

/**
 * Every statement of the file `bytes` hold, in the order of the file, and the check of each.
 *
 * @throws {@link StatementError} where the file cannot be read, and `TypeError` where `options`
 * name no format there is or are not numbers where numbers are asked for.
 */
export function read(bytes: Uint8Array, options: Options): Read {
    const { format, year, ceilings } = options;
    const written = JSON.stringify({
        format,
        year,
        ceilings: ceilings && {
            bytes: ceilings.bytes,
            line: ceilings.line,
            lines: ceilings.lines,
            field: ceilings.field,
            entries: ceilings.entries,
            depth: ceilings.depth,
        },
    });
    const asked = reader();
    return through(
        () => JSON.parse(asked.readStatements(bytes, written)) as Read,
        (kind, said) => new StatementError(kind as Kind, said),
    );
}
