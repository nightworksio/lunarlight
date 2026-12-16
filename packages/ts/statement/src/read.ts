// Detecting and reading a file: by the wasm module where it is given one, which answers the same and
// sooner, and otherwise by this package's own reader.

import { debugQuoted } from '@nightworksio/lunarlight-bytes';
import { handoff, through } from '@nightworksio/lunarlight-handoff';
import { nearest } from '@nightworksio/lunarlight-named';

import { StatementError } from './error.ts';
import { check } from './own/check.ts';
import { DEFAULTS, EARLIEST_YEAR, type Held, LATEST_YEAR } from './own/limit.ts';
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
export interface Limits {
    readonly bytes?: number | undefined;
    readonly line?: number | undefined;
    readonly lines?: number | undefined;
    readonly field?: number | undefined;
    readonly cells?: number | undefined;
    readonly file_cells?: number | undefined;
    readonly entries?: number | undefined;
    readonly depth?: number | undefined;
}

/** How a file is read. */
export interface Options {
    /**
     * The format to read it as. Left out or `null`, it is read as the format it is detected to be,
     * as in every language.
     */
    readonly format?: Format | null | undefined;
    /** The year it is read in, which settles a two-digit year: the reader reads no clock. */
    readonly year: number;
    readonly limits?: Limits | undefined;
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
 * give a year no reader reads in or a limit that is no whole number of zero or more, or name a
 * limit or a format there is not. Each is refused in the words every language refuses it in, a
 * name quoted as Rust's `{:?}` writes a string, and the year is looked at first, then each
 * limit, its value before its name, and the format last.
 */
export function read(bytes: Uint8Array, options: Options): Read {
    const { format, year, limits } = options;
    const module = taken.module();
    if (module === undefined) {
        return own(bytes, format, year, limits);
    }
    // The limits as they were given, so that the module refuses one there is not, as this
    // package's own reader does.
    const written = JSON.stringify({ format, year, limits });
    return through(
        () => JSON.parse(module.readStatements(bytes, written)) as Read,
        (kind, said) => new StatementError(kind as Kind, said),
    );
}

/** What this package's own reader answers, as the module would. */
function own(
    bytes: Uint8Array,
    named: string | null | undefined,
    year: number,
    given: Limits | undefined,
): Read {
    // What a caller written in JavaScript hands over may be anything.
    if (!whole(year) || year < EARLIEST_YEAR || year > LATEST_YEAR) {
        throw new TypeError('the year is outside what a reader reads');
    }
    const limits = held(given);
    let format: Format;
    if (named === undefined || named === null) {
        const found = detected(bytes);
        if (found === null) {
            throw notThisFormat();
        }
        format = found;
    } else {
        const found = FORMATS.find((each) => each === named);
        if (found === undefined) {
            const meant = nearest(named, FORMATS);
            const refused = `there is no format ${debugQuoted(named)}`;
            throw new TypeError(
                meant === undefined ? refused : `${refused}; did you mean ${debugQuoted(meant)}?`,
            );
        }
        format = found;
    }
    const statements = readAs(format, bytes, { limits, year }).map(answered);
    return { format, statements, checks: statements.map(check) };
}

/**
 * The limits `given` names, and the reader's own for those it leaves out. Each that is given is
 * looked at in its order, its value before its name, as every language does.
 */
function held(given: Limits | undefined): Held {
    const told: { -readonly [Name in keyof Held]: number } = { ...DEFAULTS };
    // What a caller written in JavaScript hands over may be anything.
    for (const [name, value] of Object.entries(given ?? {}) as [string, unknown][]) {
        if (value === undefined) {
            continue;
        }
        // The limit is the most a 64-bit signed number holds, as it is in PHP and in Rust.
        if (!whole(value) || value < 0 || value >= 2 ** 63) {
            throw new TypeError('a limit is a whole number of zero or more');
        }
        if (!Object.hasOwn(DEFAULTS, name)) {
            throw new TypeError(`there is no limit ${debugQuoted(name)}`);
        }
        told[name as keyof Held] = value;
    }
    return told;
}

/** Whether `value` is a whole number, which a limit and a year are. */
function whole(value: unknown): value is number {
    return Number.isInteger(value);
}
