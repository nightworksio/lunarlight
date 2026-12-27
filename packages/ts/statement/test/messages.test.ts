// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [
        messages.kindTooLarge(1),
        'the file is larger than 1 byte',
        'statement.kind.too_large',
        { limit: 1 },
    ],
    [
        messages.kindTooLarge(2),
        'the file is larger than 2 bytes',
        'statement.kind.too_large',
        { limit: 2 },
    ],
    [
        messages.kindLineTooLong(2, 1),
        'line 2 is longer than 1 byte',
        'statement.kind.line_too_long',
        { line: 2, limit: 1 },
    ],
    [
        messages.kindLineTooLong(2, 2),
        'line 2 is longer than 2 bytes',
        'statement.kind.line_too_long',
        { line: 2, limit: 2 },
    ],
    [
        messages.kindTooManyLines(1),
        'the file has more than 1 line',
        'statement.kind.too_many_lines',
        { limit: 1 },
    ],
    [
        messages.kindTooManyLines(2),
        'the file has more than 2 lines',
        'statement.kind.too_many_lines',
        { limit: 2 },
    ],
    [
        messages.kindFieldTooLong(2, 1),
        'the field ending on line 2 is longer than 1 byte',
        'statement.kind.field_too_long',
        { line: 2, limit: 1 },
    ],
    [
        messages.kindFieldTooLong(2, 2),
        'the field ending on line 2 is longer than 2 bytes',
        'statement.kind.field_too_long',
        { line: 2, limit: 2 },
    ],
    [
        messages.kindTooManyCells(2, 1),
        'the row on line 2 has more than 1 cell',
        'statement.kind.too_many_cells',
        { line: 2, limit: 1 },
    ],
    [
        messages.kindTooManyCells(2, 2),
        'the row on line 2 has more than 2 cells',
        'statement.kind.too_many_cells',
        { line: 2, limit: 2 },
    ],
    [
        messages.kindTooManyFileCells(1),
        'the file has more than 1 cell',
        'statement.kind.too_many_file_cells',
        { limit: 1 },
    ],
    [
        messages.kindTooManyFileCells(2),
        'the file has more than 2 cells',
        'statement.kind.too_many_file_cells',
        { limit: 2 },
    ],
    [
        messages.kindTooManyEntries(1),
        'the file holds more than 1 entry',
        'statement.kind.too_many_entries',
        { limit: 1 },
    ],
    [
        messages.kindTooManyEntries(2),
        'the file holds more than 2 entries',
        'statement.kind.too_many_entries',
        { limit: 2 },
    ],
    [
        messages.kindTooDeep(1),
        'the XML nests deeper than 1 element',
        'statement.kind.too_deep',
        { limit: 1 },
    ],
    [
        messages.kindTooDeep(2),
        'the XML nests deeper than 2 elements',
        'statement.kind.too_deep',
        { limit: 2 },
    ],
    [
        messages.kindUnreadable('r1'),
        'the file could not be read (r1)',
        'statement.kind.unreadable',
        { reason: null },
    ],
    [
        messages.kindNotText(),
        'the file is not text in the encoding its format uses',
        'statement.kind.not_text',
        {},
    ],
    [messages.kindDtd(2), 'line 2 declares a document type', 'statement.kind.dtd', { line: 2 }],
    [
        messages.kindEntity(2),
        'line 2 refers to an entity XML does not define',
        'statement.kind.entity',
        { line: 2 },
    ],
    [
        messages.kindNotThisFormat(),
        'the file is not the format it was read as',
        'statement.kind.not_this_format',
        {},
    ],
    [
        messages.kindMalformed(2),
        'line 2 is not shaped as the format requires',
        'statement.kind.malformed',
        { line: 2 },
    ],
    [
        messages.kindBadTotal(2),
        'the totals on line 2 are not those of the records before it',
        'statement.kind.bad_total',
        { line: 2 },
    ],
    [
        messages.kindBadAmount(2),
        'the amount on line 2 is not a number',
        'statement.kind.bad_amount',
        { line: 2 },
    ],
    [
        messages.kindAmountOutOfRange(2),
        'the amount on line 2 is too large',
        'statement.kind.amount_out_of_range',
        { line: 2 },
    ],
    [
        messages.kindBadDate(2),
        'the date on line 2 is not a day',
        'statement.kind.bad_date',
        { line: 2 },
    ],
    [
        messages.kindBadCurrency(2),
        'the currency on line 2 is not three letters',
        'statement.kind.bad_currency',
        { line: 2 },
    ],
    [
        messages.kindBadDirection(2),
        'line 2 does not say whether the money came in or went out',
        'statement.kind.bad_direction',
        { line: 2 },
    ],
    [
        messages.kindNoAccount(2),
        'the entry on line 2 comes before any account is named',
        'statement.kind.no_account',
        { line: 2 },
    ],
    [
        messages.kindNoCurrency(2),
        'the entry on line 2 comes before any currency is stated',
        'statement.kind.no_currency',
        { line: 2 },
    ],
    [
        messages.kindNoDate(2),
        'the entry on line 2 states no day',
        'statement.kind.no_date',
        { line: 2 },
    ],
    [
        messages.kindMissingColumn('n1'),
        'the header has no `n1` column',
        'statement.kind.missing_column',
        { name: 'n1' },
    ],
    [
        messages.kindDuplicateColumn(),
        'the header names a column twice',
        'statement.kind.duplicate_column',
        {},
    ],
    [
        messages.kindRaggedRow(2),
        'the row on line 2 is not as wide as the header',
        'statement.kind.ragged_row',
        { line: 2 },
    ],
    [
        messages.kindUnknownEvent(2),
        'the row on line 2 is of an event the profile does not know',
        'statement.kind.unknown_event',
        { line: 2 },
    ],
    [
        messages.kindUnsupportedLanguage(),
        'the header matches no language the reader has a profile for',
        'statement.kind.unsupported_language',
        {},
    ],
    [
        messages.unmadeNoSuchFormat('n1'),
        'there is no format "n1"',
        'statement.unmade.no_such_format',
        { name: null },
    ],
    [
        messages.unmadeNoSuchFormatMeant('n1', 'm1'),
        'there is no format "n1"; did you mean "m1"?',
        'statement.unmade.no_such_format_meant',
        { name: null, meant: 'm1' },
    ],
    [
        messages.unmadeNoSuchLimit('n1'),
        'there is no limit "n1"',
        'statement.unmade.no_such_limit',
        { name: null },
    ],
    [
        messages.unmadeNotALimit(),
        'a limit is a whole number of zero or more',
        'statement.unmade.not_a_limit',
        {},
    ],
    [
        messages.unmadeYearOutOfReach(),
        'the year is outside what a reader reads',
        'statement.unmade.year_out_of_reach',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
