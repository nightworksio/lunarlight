// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [messages.kindTooLarge(), 'the file is larger than is read', 'csv.kind.too_large', {}],
    [
        messages.kindNotText(),
        'a byte is not text in an encoding that is read',
        'csv.kind.not_text',
        {},
    ],
    [messages.kindUnclosed(), 'a quoted cell has no closing quote', 'csv.kind.unclosed', {}],
    [
        messages.kindTooManyRows(),
        'the file has more rows than are read',
        'csv.kind.too_many_rows',
        {},
    ],
    [messages.kindRowTooLong(), 'a row is longer than is read', 'csv.kind.row_too_long', {}],
    [
        messages.kindTooManyCells(),
        'a row has more cells than are read',
        'csv.kind.too_many_cells',
        {},
    ],
    [
        messages.kindTooManyFileCells(),
        'the file has more cells than are read',
        'csv.kind.too_many_file_cells',
        {},
    ],
    [messages.kindCellTooLong(), 'a cell is longer than is read', 'csv.kind.cell_too_long', {}],
    [
        messages.partAt(within, 2),
        'within, at byte 2',
        'csv.part.at',
        { what: { id: 'acme.within', arguments: {} }, at: 2 },
    ],
    [
        messages.partBytes(within, 1),
        'within, which is 1 byte',
        'csv.part.bytes',
        { what: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.partBytes(within, 2),
        'within, which is 2 bytes',
        'csv.part.bytes',
        { what: { id: 'acme.within', arguments: {} }, most: 2 },
    ],
    [
        messages.partRows(within, 1),
        'within, which is 1 row',
        'csv.part.rows',
        { what: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.partRows(within, 2),
        'within, which is 2 rows',
        'csv.part.rows',
        { what: { id: 'acme.within', arguments: {} }, most: 2 },
    ],
    [
        messages.partCells(within, 1),
        'within, which is 1 cell',
        'csv.part.cells',
        { what: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.partCells(within, 2),
        'within, which is 2 cells',
        'csv.part.cells',
        { what: { id: 'acme.within', arguments: {} }, most: 2 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
