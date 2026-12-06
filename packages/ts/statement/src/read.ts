// Detecting and reading a file, which the wasm module does: this package hands it the bytes and the
// options, and reads its answers.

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

let module: Module | undefined;

/**
 * Makes this package read with the wasm module, where it carries the reader at this package's
 * version, and answers whether it does.
 *
 * Give it the module's exports once the module is started, or a promise of them, such as
 * `import('@nightworksio/lunarlight-wasm')`. A module that is missing, not started, built without the
 * reader or of another version is refused, and nothing can be read until one is given. The last
 * module given decides.
 */
export async function useWasm(given: unknown): Promise<boolean> {
    module = undefined;
    try {
        module = matching(await given);
    } catch {
        // A module that cannot be loaded or asked is one that is refused.
    }
    return module !== undefined;
}

function matching(given: unknown): Module | undefined {
    const candidate = given as Partial<Module> | null | undefined;
    const exported = [candidate?.versions, candidate?.detect, candidate?.readStatements];
    if (!exported.every((one) => typeof one === 'function')) {
        return undefined;
    }
    const versions = JSON.parse((candidate as Module).versions()) as Record<string, unknown> | null;
    return versions?.['statement'] === VERSION ? (candidate as Module) : undefined;
}

/** The module, which this package cannot read without. */
function reader(): Module {
    if (module === undefined) {
        throw new Error(
            'a bank statement is read by the wasm module, which this package has no reader in place of: hand it to useWasm first',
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
    try {
        return JSON.parse(asked.readStatements(bytes, written)) as Read;
    } catch (error) {
        const thrown = error as { readonly kind?: unknown; readonly message?: unknown } | null;
        const kind = thrown?.kind;
        const said = String(thrown?.message);
        if (kind === 'request') {
            throw new TypeError(said);
        }
        throw typeof kind === 'string' ? new StatementError(kind as Kind, said) : error;
    }
}
