// Detecting and reading a file: by the wasm module where it is given one, which answers the same and
// sooner, and otherwise by this package's own reader.

import { debugQuoted } from '@nightworksio/lunarlight-bytes';
import { handoff, through } from '@nightworksio/lunarlight-handoff';

import { StatementError } from './error.ts';
import { check } from './own/check.ts';
import { DEFAULTS, type Held } from './own/ceiling.ts';
import { detect as detected, readAs } from './own/format.ts';
import { written as answered } from './own/model.ts';
import { notThisFormat } from './own/refused.ts';
import type { Format, Kind, Read } from './statement.ts';

export { StatementError } from './error.ts';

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
 * reader or of another version is refused, and this package's own reader, which answers the same,
 * reads until one is given: {@link whyNot} says which of those it was. The call made last decides,
 * whichever settles first.
 */
export function useWasm(given: unknown): Promise<boolean> {
    return taken.use(given);
}

/** Why no module reads, in words for a log, or nothing where one does. */
export function whyNot(): string | undefined {
    return taken.whyNot();
}

/** The formats there are, by their name. */
const FORMATS: readonly Format[] = [
    'camt052',
    'camt053',
    'camt054',
    'mt940',
    'coda',
    'paypal-csv',
    'asn-csv',
    'ing-nl-csv',
    'n26-csv',
    'revolut-csv',
];

/**
 * The format `bytes` are in, or `null` where they are in none. It looks at the start of the file,
 * and does not read the whole of it.
 */
export function detect(bytes: Uint8Array): Format | null {
    const module = taken.module();
    return module === undefined
        ? detected(bytes)
        : ((module.detect(bytes) as Format | undefined) ?? null);
}

/**
 * Every statement of the file `bytes` hold, in the order of the file, and the check of each.
 *
 * @throws {@link StatementError} where the file cannot be read, and `TypeError` where `options`
 * name a format or a ceiling there is not or are not numbers where numbers are asked for. A name
 * there is not is refused in the words every language refuses it in, quoted as Rust's `{:?}`
 * writes a string.
 */
export function read(bytes: Uint8Array, options: Options): Read {
    const { format, year, ceilings } = options;
    const module = taken.module();
    if (module === undefined) {
        return own(bytes, format, year, held(ceilings));
    }
    // The ceilings as they were given, so that the module refuses one there is not, as this
    // package's own reader does.
    const written = JSON.stringify({ format, year, ceilings });
    return through(
        () => JSON.parse(module.readStatements(bytes, written)) as Read,
        (kind, said) => new StatementError(kind as Kind, said),
    );
}

/** What this package's own reader answers, as the module would. */
function own(bytes: Uint8Array, named: string | undefined, year: number, ceilings: Held): Read {
    if (!Number.isInteger(year) || year < -32_768 || year > 32_767) {
        throw new TypeError(`the year ${String(year)} is not a whole number a year can be`);
    }
    let format: Format;
    if (named === undefined) {
        const found = detected(bytes);
        if (found === null) {
            throw notThisFormat();
        }
        format = found;
    } else {
        const found = FORMATS.find((each) => each === named);
        if (found === undefined) {
            throw new TypeError(`there is no format ${debugQuoted(named)}`);
        }
        format = found;
    }
    const statements = readAs(format, bytes, { ceilings, year }).map(answered);
    return { format, statements, checks: statements.map(check) };
}

/**
 * The ceilings `given` names, and the reader's own for those it leaves out. Each that is given is
 * looked at in its order, its value before its name, as every language does.
 */
function held(given: Ceilings | undefined): Held {
    const told: { -readonly [Name in keyof Held]: number } = { ...DEFAULTS };
    // What a caller written in JavaScript hands over may be anything.
    for (const [name, value] of Object.entries(given ?? {}) as [string, unknown][]) {
        if (value === undefined) {
            continue;
        }
        if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0) {
            throw new TypeError(`the ceiling ${name} is not a whole number of none or more`);
        }
        if (!Object.hasOwn(DEFAULTS, name)) {
            throw new TypeError(`there is no ceiling ${debugQuoted(name)}`);
        }
        told[name as keyof Held] = value;
    }
    return told;
}
