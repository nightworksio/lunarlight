// What this package answers for a vector of `vectors/csv/`, whose shapes are written at the head of
// `crates/lunarlight-csv/tests/vectors.rs`. The kind of a case is its directory, which `cases.ts`
// hands over as `kind`.

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import { type Delimiter, Limits, Reading, Writer, guarded, unguarded } from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'read':
            return read(fields(rest, ['text', 'hex', 'delimiter', 'windows_1252', 'limits']));
        case 'write': {
            const { rows, delimiter } = fields(rest, ['rows', 'delimiter']);
            const writer = new Writer((optional(delimiter) ?? ',') as Delimiter);
            return list(rows)
                .map((row) => writer.row(list(row).map(text)))
                .join('');
        }
        case 'guard': {
            const cell = text(fields(rest, ['cell'])['cell']);
            const written = guarded(cell);
            if (unguarded(written) !== cell) {
                throw new TypeError(`the guard on ${JSON.stringify(cell)} does not come off again`);
            }
            return { guarded: written, unguarded: unguarded(cell) };
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/**
 * What a refusal names beside its kind: the line its row starts on or its byte is on, and the byte
 * that is not text, each only where the refusal has one.
 */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    const { line, at } = error as { readonly line?: number; readonly at?: number };
    return { ...(line === undefined ? {} : { line }), ...(at === undefined ? {} : { at }) };
}

/** The table the vector's file is read into, as a vector writes it. */
function read(input: Fields): unknown {
    let reading = new Reading();
    const delimiter = optional(input['delimiter']);
    if (delimiter !== undefined) {
        reading = reading.delimiter(delimiter as Delimiter);
    }
    if (input['windows_1252'] === true) {
        reading = reading.windows1252();
    }
    if (input['limits'] !== undefined) {
        reading = reading.limits(
            limits(
                fields(input['limits'], [
                    'bytes',
                    'rows',
                    'row_bytes',
                    'cells',
                    'file_cells',
                    'cell_bytes',
                ]),
            ),
        );
    }
    const [file, hex] = [optional(input['text']), optional(input['hex'])];
    const table =
        file !== undefined && hex === undefined
            ? reading.text(file)
            : reading.read(bytesOf(hex ?? ''));
    return {
        delimiter: table.delimiter(),
        encoding: table.encoding(),
        marked: table.marked(),
        rows: table.rows().map((row) => ({ line: row.line(), cells: row.cells() })),
    };
}

/** The limits a vector sets, each its default where it sets none. */
function limits(set: Fields): Limits {
    const number = (name: string): number | undefined => {
        const value = set[name];
        if (value !== undefined && typeof value !== 'number') {
            throw new TypeError(`${JSON.stringify(value)} is no number`);
        }
        return value;
    };
    const defaults = new Limits();
    return new Limits(
        number('bytes') ?? defaults.mostBytes(),
        number('rows') ?? defaults.mostRows(),
        number('row_bytes') ?? defaults.mostRowBytes(),
        number('cell_bytes') ?? defaults.mostCellBytes(),
        number('cells') ?? defaults.mostCells(),
        number('file_cells') ?? defaults.mostFileCells(),
    );
}

/** The bytes `hex` writes, two digits each. */
function bytesOf(hex: string): Uint8Array {
    return Uint8Array.from(hex.match(/../g) ?? [], (pair) => Number.parseInt(pair, 16));
}
