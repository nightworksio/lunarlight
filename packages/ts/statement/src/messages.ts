// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * The file is a bank's export of what came into and went out of an account.
 *
 * `statement.kind.too_large`
 */
export function kindTooLarge(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('statement.kind.too_large', `the file is larger than ${limit} byte`, given);
    }
    return new said.Message('statement.kind.too_large', `the file is larger than ${limit} bytes`, given);
}

/**
 * The file is a bank's export of what came into and went out of an account.
 *
 * `statement.kind.line_too_long`
 */
export function kindLineTooLong(line: number | bigint, limit: number | bigint): said.Message {
    const given = [
        said.publicly('line', said.whole(line)),
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('statement.kind.line_too_long', `line ${line} is longer than ${limit} byte`, given);
    }
    return new said.Message('statement.kind.line_too_long', `line ${line} is longer than ${limit} bytes`, given);
}

/**
 * The file is a bank's export of what came into and went out of an account.
 *
 * `statement.kind.too_many_lines`
 */
export function kindTooManyLines(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('statement.kind.too_many_lines', `the file has more than ${limit} line`, given);
    }
    return new said.Message('statement.kind.too_many_lines', `the file has more than ${limit} lines`, given);
}

/**
 * The file is a bank's export of what came into and went out of an account. A field is one value in it.
 *
 * `statement.kind.field_too_long`
 */
export function kindFieldTooLong(line: number | bigint, limit: number | bigint): said.Message {
    const given = [
        said.publicly('line', said.whole(line)),
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('statement.kind.field_too_long', `the field ending on line ${line} is longer than ${limit} byte`, given);
    }
    return new said.Message('statement.kind.field_too_long', `the field ending on line ${line} is longer than ${limit} bytes`, given);
}

/**
 * The file is a table, a row on each line, and the header names its columns.
 *
 * `statement.kind.too_many_cells`
 */
export function kindTooManyCells(line: number | bigint, limit: number | bigint): said.Message {
    const given = [
        said.publicly('line', said.whole(line)),
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('statement.kind.too_many_cells', `the row on line ${line} has more than ${limit} cell`, given);
    }
    return new said.Message('statement.kind.too_many_cells', `the row on line ${line} has more than ${limit} cells`, given);
}

/**
 * The file is a table, a row on each line, and the header names its columns.
 *
 * `statement.kind.too_many_file_cells`
 */
export function kindTooManyFileCells(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('statement.kind.too_many_file_cells', `the file has more than ${limit} cell`, given);
    }
    return new said.Message('statement.kind.too_many_file_cells', `the file has more than ${limit} cells`, given);
}

/**
 * An entry is one payment to or from the account.
 *
 * `statement.kind.too_many_entries`
 */
export function kindTooManyEntries(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('statement.kind.too_many_entries', `the file holds more than ${limit} entry`, given);
    }
    return new said.Message('statement.kind.too_many_entries', `the file holds more than ${limit} entries`, given);
}

/**
 * XML is a way to write a document with tags. One element may be in another.
 *
 * `statement.kind.too_deep`
 */
export function kindTooDeep(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('statement.kind.too_deep', `the XML nests deeper than ${limit} element`, given);
    }
    return new said.Message('statement.kind.too_deep', `the XML nests deeper than ${limit} elements`, given);
}

/**
 * The file is a bank's export of what came into and went out of an account. The reason is what the system said, in English.
 *
 * `statement.kind.unreadable`
 */
export function kindUnreadable(reason: string): said.Message {
    return new said.Message('statement.kind.unreadable', `the file could not be read (${reason})`, [
        said.privately('reason', said.text(reason)),
    ]);
}

/**
 * The file is a bank's export of what came into and went out of an account. An encoding is a way to write characters as bytes.
 *
 * `statement.kind.not_text`
 */
export function kindNotText(): said.Message {
    return new said.Message('statement.kind.not_text', 'the file is not text in the encoding its format uses');
}

/**
 * XML is a way to write a document with tags. A document type is a part of a file that describes the rest.
 *
 * `statement.kind.dtd`
 */
export function kindDtd(line: number | bigint): said.Message {
    return new said.Message('statement.kind.dtd', `line ${line} declares a document type`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * XML is a way to write a document with tags. An entity is a name that stands for a character.
 *
 * `statement.kind.entity`
 */
export function kindEntity(line: number | bigint): said.Message {
    return new said.Message('statement.kind.entity', `line ${line} refers to an entity XML does not define`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * The file is a bank's export of what came into and went out of an account.
 *
 * `statement.kind.not_this_format`
 */
export function kindNotThisFormat(): said.Message {
    return new said.Message('statement.kind.not_this_format', 'the file is not the format it was read as');
}

/**
 * The file is a bank's export of what came into and went out of an account.
 *
 * `statement.kind.malformed`
 */
export function kindMalformed(line: number | bigint): said.Message {
    return new said.Message('statement.kind.malformed', `line ${line} is not shaped as the format requires`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * The file is a bank's export of what came into and went out of an account. A total counts or adds up the lines before it.
 *
 * `statement.kind.bad_total`
 */
export function kindBadTotal(line: number | bigint): said.Message {
    return new said.Message('statement.kind.bad_total', `the totals on line ${line} are not those of the records before it`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * The file is a bank's export of what came into and went out of an account.
 *
 * `statement.kind.bad_amount`
 */
export function kindBadAmount(line: number | bigint): said.Message {
    return new said.Message('statement.kind.bad_amount', `the amount on line ${line} is not a number`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * The file is a bank's export of what came into and went out of an account.
 *
 * `statement.kind.amount_out_of_range`
 */
export function kindAmountOutOfRange(line: number | bigint): said.Message {
    return new said.Message('statement.kind.amount_out_of_range', `the amount on line ${line} is too large`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * The file is a bank's export of what came into and went out of an account.
 *
 * `statement.kind.bad_date`
 */
export function kindBadDate(line: number | bigint): said.Message {
    return new said.Message('statement.kind.bad_date', `the date on line ${line} is not a day`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * A currency is written as three letters, such as EUR.
 *
 * `statement.kind.bad_currency`
 */
export function kindBadCurrency(line: number | bigint): said.Message {
    return new said.Message('statement.kind.bad_currency', `the currency on line ${line} is not three letters`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * The file is a bank's export of what came into and went out of an account.
 *
 * `statement.kind.bad_direction`
 */
export function kindBadDirection(line: number | bigint): said.Message {
    return new said.Message('statement.kind.bad_direction', `line ${line} does not say whether the money came in or went out`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * An entry is one payment to or from the account.
 *
 * `statement.kind.no_account`
 */
export function kindNoAccount(line: number | bigint): said.Message {
    return new said.Message('statement.kind.no_account', `the entry on line ${line} comes before any account is named`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * An entry is one payment to or from the account. A currency is such as EUR.
 *
 * `statement.kind.no_currency`
 */
export function kindNoCurrency(line: number | bigint): said.Message {
    return new said.Message('statement.kind.no_currency', `the entry on line ${line} comes before any currency is stated`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * An entry is one payment to or from the account.
 *
 * `statement.kind.no_date`
 */
export function kindNoDate(line: number | bigint): said.Message {
    return new said.Message('statement.kind.no_date', `the entry on line ${line} states no day`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * The file is a table, a row on each line, and the header names its columns.
 *
 * `statement.kind.missing_column`
 */
export function kindMissingColumn(name: string): said.Message {
    return new said.Message('statement.kind.missing_column', `the header has no \`${name}\` column`, [
        said.publicly('name', said.text(name)),
    ]);
}

/**
 * The file is a table, a row on each line, and the header names its columns.
 *
 * `statement.kind.duplicate_column`
 */
export function kindDuplicateColumn(): said.Message {
    return new said.Message('statement.kind.duplicate_column', 'the header names a column twice');
}

/**
 * The file is a table, a row on each line, and the header names its columns.
 *
 * `statement.kind.ragged_row`
 */
export function kindRaggedRow(line: number | bigint): said.Message {
    return new said.Message('statement.kind.ragged_row', `the row on line ${line} is not as wide as the header`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * The file is a table, a row on each line, and the header names its columns. The event says what the row is, such as a payment or a refund.
 *
 * `statement.kind.unknown_event`
 */
export function kindUnknownEvent(line: number | bigint): said.Message {
    return new said.Message('statement.kind.unknown_event', `the row on line ${line} is of an event the profile does not know`, [
        said.publicly('line', said.whole(line)),
    ]);
}

/**
 * The file is a table, a row on each line, and the header names its columns. The columns are named in the language of the account.
 *
 * `statement.kind.unsupported_language`
 */
export function kindUnsupportedLanguage(): said.Message {
    return new said.Message('statement.kind.unsupported_language', 'the header matches no language the reader has a profile for');
}

/**
 * A program that reads such files is written with it; nobody who uses the program sees it. The name is the one that was given.
 *
 * `statement.unmade.no_such_format`
 */
export function unmadeNoSuchFormat(name: string): said.Message {
    return new said.Message('statement.unmade.no_such_format', `there is no format ${said.quoted(name)}`, [
        said.privately('name', said.text(name)),
    ]);
}

/**
 * A program that reads such files is written with it; nobody who uses the program sees it. The first name is the one that was given, and the second one there is.
 *
 * `statement.unmade.no_such_format_meant`
 */
export function unmadeNoSuchFormatMeant(name: string, meant: string): said.Message {
    return new said.Message('statement.unmade.no_such_format_meant', `there is no format ${said.quoted(name)}; did you mean ${said.quoted(meant)}?`, [
        said.privately('name', said.text(name)),
        said.publicly('meant', said.text(meant)),
    ]);
}

/**
 * A program that reads such files is written with it; nobody who uses the program sees it. The name is the one that was given.
 *
 * `statement.unmade.no_such_limit`
 */
export function unmadeNoSuchLimit(name: string): said.Message {
    return new said.Message('statement.unmade.no_such_limit', `there is no limit ${said.quoted(name)}`, [
        said.privately('name', said.text(name)),
    ]);
}

/**
 * A program that reads such files is written with it; nobody who uses the program sees it.
 *
 * `statement.unmade.not_a_limit`
 */
export function unmadeNotALimit(): said.Message {
    return new said.Message('statement.unmade.not_a_limit', 'a limit is a whole number of zero or more');
}

/**
 * A program that reads such files is written with it; nobody who uses the program sees it.
 *
 * `statement.unmade.year_out_of_reach`
 */
export function unmadeYearOutOfReach(): said.Message {
    return new said.Message('statement.unmade.year_out_of_reach', 'the year is outside what a reader reads');
}
