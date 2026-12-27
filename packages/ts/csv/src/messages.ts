// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * CSV is a table written as text: a row on each line, its cells split by commas.
 *
 * `csv.kind.too_large`
 */
export function kindTooLarge(): said.Message {
    return new said.Message('csv.kind.too_large', 'the file is larger than is read');
}

/**
 * CSV is a table written as text: a row on each line, its cells split by commas. An encoding is a way to write characters as bytes.
 *
 * `csv.kind.not_text`
 */
export function kindNotText(): said.Message {
    return new said.Message('csv.kind.not_text', 'a byte is not text in an encoding that is read');
}

/**
 * CSV is a table written as text: a row on each line, its cells split by commas. A cell that holds a comma stands between quotes.
 *
 * `csv.kind.unclosed`
 */
export function kindUnclosed(): said.Message {
    return new said.Message('csv.kind.unclosed', 'a quoted cell has no closing quote');
}

/**
 * CSV is a table written as text: a row on each line, its cells split by commas.
 *
 * `csv.kind.too_many_rows`
 */
export function kindTooManyRows(): said.Message {
    return new said.Message('csv.kind.too_many_rows', 'the file has more rows than are read');
}

/**
 * CSV is a table written as text: a row on each line, its cells split by commas.
 *
 * `csv.kind.row_too_long`
 */
export function kindRowTooLong(): said.Message {
    return new said.Message('csv.kind.row_too_long', 'a row is longer than is read');
}

/**
 * CSV is a table written as text: a row on each line, its cells split by commas.
 *
 * `csv.kind.too_many_cells`
 */
export function kindTooManyCells(): said.Message {
    return new said.Message('csv.kind.too_many_cells', 'a row has more cells than are read');
}

/**
 * CSV is a table written as text: a row on each line, its cells split by commas.
 *
 * `csv.kind.too_many_file_cells`
 */
export function kindTooManyFileCells(): said.Message {
    return new said.Message('csv.kind.too_many_file_cells', 'the file has more cells than are read');
}

/**
 * CSV is a table written as text: a row on each line, its cells split by commas.
 *
 * `csv.kind.cell_too_long`
 */
export function kindCellTooLong(): said.Message {
    return new said.Message('csv.kind.cell_too_long', 'a cell is longer than is read');
}

/**
 * What is one of the messages under `kind`. The bytes are those of the file, counted from 0.
 *
 * `csv.part.at`
 */
export function partAt(what: said.Message, at: number | bigint): said.Message {
    return new said.Message('csv.part.at', `${what.english}, at byte ${at}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('at', said.whole(at)),
    ]);
}

/**
 * What is one of the messages under `kind`. The number is the most that is read.
 *
 * `csv.part.bytes`
 */
export function partBytes(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('csv.part.bytes', `${what.english}, which is ${most} byte`, given);
    }
    return new said.Message('csv.part.bytes', `${what.english}, which is ${most} bytes`, given);
}

/**
 * What is one of the messages under `kind`. The number is the most that is read.
 *
 * `csv.part.rows`
 */
export function partRows(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('csv.part.rows', `${what.english}, which is ${most} row`, given);
    }
    return new said.Message('csv.part.rows', `${what.english}, which is ${most} rows`, given);
}

/**
 * What is one of the messages under `kind`. The number is the most that is read.
 *
 * `csv.part.cells`
 */
export function partCells(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('csv.part.cells', `${what.english}, which is ${most} cell`, given);
    }
    return new said.Message('csv.part.cells', `${what.english}, which is ${most} cells`, given);
}
