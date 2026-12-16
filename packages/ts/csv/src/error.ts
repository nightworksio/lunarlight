// Why a file is not read, by the name each reason has in every language, and the words the Rust
// crate says it in.

import { numbered } from '@nightworksio/lunarlight-bytes';
import type { DecodeError } from '@nightworksio/lunarlight-lines';

/** Why a file is not read. */
export type Reason =
    | 'too_large'
    | 'not_text'
    | 'unclosed'
    | 'too_many_rows'
    | 'row_too_long'
    | 'too_many_cells'
    | 'too_many_file_cells'
    | 'cell_too_long';

/** What each reason says, without where or how much, in the order the Rust crate declares them. */
const WORDS: Readonly<Record<Reason, string>> = {
    too_large: 'the file is larger than is read',
    not_text: 'a byte is not text in an encoding that is read',
    unclosed: 'a quoted cell has no closing quote',
    too_many_rows: 'the file has more rows than are read',
    row_too_long: 'a row is longer than is read',
    too_many_cells: 'a row has more cells than are read',
    too_many_file_cells: 'the file has more cells than are read',
    cell_too_long: 'a cell is longer than is read',
};

/** Every reason, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Reason, string])[] = Object.entries(WORDS) as [
    Reason,
    string,
][];

/** What `reason` says, without where or how much. */
export function says(reason: Reason): string {
    return WORDS[reason];
}

/** What a limit a reason names counts where it is not bytes, as one and as many: `1 row`, `2 rows`. */
const UNITS: Partial<Readonly<Record<Reason, readonly [string, string]>>> = {
    too_many_rows: ['row', 'rows'],
    too_many_cells: ['cell', 'cells'],
    too_many_file_cells: ['cell', 'cells'],
};

/** `, which is 1 row`, `, which is 2 rows`: the limit `kind` names, or nothing. */
function limit(kind: Reason, most: number | undefined): string {
    if (most === undefined) {
        return '';
    }
    const [one, many] = UNITS[kind] ?? ['byte', 'bytes'];
    return `, which is ${numbered(most, one, many)}`;
}

/** Where a refusal is, and the limit it passed. */
export interface Place {
    /** The line it is on, counted from one at `\n`, for what is about a row or a byte. */
    readonly line?: number;
    /** The byte of the file that is not text, its byte order mark counted. */
    readonly at?: number;
    /** The limit the file passed, for a reason that is one. */
    readonly most?: number;
}

/**
 * Why a file was refused, and where. It holds nothing of the file: a cell may be anything its
 * author wrote, a credential included, and an error is the thing most often printed.
 */
export class CsvError extends Error {
    override readonly name = 'CsvError';
    /** The reason's name, the same in every language. */
    readonly kind: Reason;
    /** The line it is on, counted from one at `\n`, or nothing for what is about the whole file. */
    readonly line: number | undefined;
    /** The byte of the file that is not text, its byte order mark counted, or nothing. */
    readonly at: number | undefined;
    /** The limit the file passed, for a reason that is one. */
    readonly most: number | undefined;

    /** @internal */
    constructor(kind: Reason, place: Place = {}) {
        const { line, at, most } = place;
        super(
            (line === undefined ? '' : `line ${String(line)}: `) +
                says(kind) +
                (at === undefined ? '' : `, at byte ${String(at)}`) +
                limit(kind, most),
        );
        this.kind = kind;
        this.line = line;
        this.at = at;
        this.most = most;
    }
}

/**
 * The refusal of bytes `lines` did not read as text, `most` the bytes a file may have: too many of
 * them where the fault has no place, and otherwise a byte that is not text, at the byte and on the
 * line the decoding says. @internal
 */
export function decodeRefused(error: DecodeError, most: number): CsvError {
    const { place } = error;
    return place === undefined
        ? new CsvError('too_large', { most })
        : new CsvError('not_text', { line: place.line, at: place.offset });
}
