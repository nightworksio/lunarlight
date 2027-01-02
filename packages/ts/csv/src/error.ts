// Why a file is not read, by the name each kind has in every language, and the words the Rust
// crate says it in.

import { type DecodeError, Refusal, onLine } from '@nightworksio/lunarlight-lines';
import {
    type Message,
    type Said,
    type Says,
    kindsOf,
    refused,
    saysOf,
} from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** Why a file is not read. */
export type Kind =
    | 'too_large'
    | 'not_text'
    | 'unclosed'
    | 'too_many_rows'
    | 'row_too_long'
    | 'too_many_cells'
    | 'too_many_file_cells'
    | 'cell_too_long';

/** What each kind says, without where or how much, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Kind, () => Message>> = {
    too_large: () => refused.fileTooLarge(),
    not_text: () => messages.kindNotText(),
    unclosed: () => messages.kindUnclosed(),
    too_many_rows: () => messages.kindTooManyRows(),
    row_too_long: () => messages.kindRowTooLong(),
    too_many_cells: () => messages.kindTooManyCells(),
    too_many_file_cells: () => messages.kindTooManyFileCells(),
    cell_too_long: () => messages.kindCellTooLong(),
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = kindsOf(SAID);

/** What `kind` says, without where or how much. */
export const says: (kind: Kind) => string = saysOf(SAID);

/** The message that says how many of what is read, where a limit counts no bytes. */
const COUNTED: Readonly<Partial<Record<Kind, (what: Message, most: number) => Message>>> = {
    too_many_rows: messages.partRows,
    too_many_cells: messages.partCells,
    too_many_file_cells: messages.partCells,
};

/** `what`, and `, which is 1 row`: the limit `kind` names, where the file passed one. */
function within(what: Message, kind: Kind, most: number | undefined): Message {
    return most === undefined ? what : (COUNTED[kind] ?? messages.partBytes)(what, most);
}

/**
 * Why a file was refused, and where: the byte of the file, its byte order mark counted, and the
 * line that byte is on, counted at `\n`, the shape of the Rust crate's `Refusal`. A row is refused
 * at the byte it starts at, the rows of a file at the first row past the limit, a byte that is not
 * text where it is, and a file of more bytes than are read at the limit. It holds nothing of the
 * file: a cell may be anything its author wrote, a credential included, and an error is the thing
 * most often printed.
 */
export class CsvError extends Refusal<Kind> implements Says {
    override readonly name = 'CsvError';
    /** The limit the file passed, for a kind that is one. */
    readonly most: number | undefined;
    /** What it says, in no language. */
    readonly said: Said;

    /**
     * @internal at the byte `at` of the file `text`, or on the line `text` where that is known,
     *     `most` the limit it passed
     */
    constructor(kind: Kind, text: Uint8Array | number, at: number, most?: number) {
        const fault = within(SAID[kind](), kind, most);
        super(kind, fault.english, text, at, 'newline');
        this.most = most;
        this.said = onLine(this.line, fault).said;
    }
}

/**
 * The refusal of `bytes` that `lines` did not read as text, `most` the bytes a file may have: too
 * many of them, at the limit, where the fault has no place, and otherwise a byte that is not text,
 * at the byte and on the line the decoding says. @internal
 */
export function decodeRefused(error: DecodeError, bytes: Uint8Array, most: number): CsvError {
    const { place } = error;
    return place === undefined
        ? new CsvError('too_large', bytes, most, most)
        : new CsvError('not_text', place.line, place.offset);
}
