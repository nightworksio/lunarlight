// Why a file is not read, by the name each reason has in every language, and the words the Rust
// crate says it in.

import { type DecodeError, onLine } from '@nightworksio/lunarlight-lines';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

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
const SAID: Readonly<Record<Reason, () => Message>> = {
    too_large: () => messages.kindTooLarge(),
    not_text: () => messages.kindNotText(),
    unclosed: () => messages.kindUnclosed(),
    too_many_rows: () => messages.kindTooManyRows(),
    row_too_long: () => messages.kindRowTooLong(),
    too_many_cells: () => messages.kindTooManyCells(),
    too_many_file_cells: () => messages.kindTooManyFileCells(),
    cell_too_long: () => messages.kindCellTooLong(),
};

/** Every reason, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Reason, string])[] = Object.entries(SAID).map(
    ([name, message]) => [name as Reason, message().english] as const,
);

/** What `reason` says, without where or how much. */
export function says(reason: Reason): string {
    return SAID[reason]().english;
}

/** The message that says how many of what is read, where a limit counts no bytes. */
const COUNTED: Readonly<Partial<Record<Reason, (what: Message, most: number) => Message>>> = {
    too_many_rows: messages.partRows,
    too_many_cells: messages.partCells,
    too_many_file_cells: messages.partCells,
};

/** `what`, and `, which is 1 row`: the limit `kind` names, where the file passed one. */
function within(what: Message, kind: Reason, most: number | undefined): Message {
    return most === undefined ? what : (COUNTED[kind] ?? messages.partBytes)(what, most);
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
export class CsvError extends Error implements Says {
    override readonly name = 'CsvError';
    /** The reason's name, the same in every language. */
    readonly kind: Reason;
    /** The line it is on, counted from one at `\n`, or nothing for what is about the whole file. */
    readonly line: number | undefined;
    /** The byte of the file that is not text, its byte order mark counted, or nothing. */
    readonly at: number | undefined;
    /** The limit the file passed, for a reason that is one. */
    readonly most: number | undefined;
    /** What it says, in no language. */
    readonly said: Said;

    /** @internal */
    constructor(kind: Reason, place: Place = {}) {
        const { line, at, most } = place;
        const reason = SAID[kind]();
        const placed = at === undefined ? reason : messages.partAt(reason, at);
        const fault = within(placed, kind, most);
        const message = line === undefined ? fault : onLine(line, fault);
        super(message.english);
        this.kind = kind;
        this.line = line;
        this.at = at;
        this.most = most;
        this.said = message.said;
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
