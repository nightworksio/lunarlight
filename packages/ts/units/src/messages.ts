// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The text is one that should be a size, such as 5 MB. */
export function sizeEmpty(): said.Message {
    return new said.Message('units.size.empty', 'the text holds no size');
}

/** The text is one that should be a size, such as 5 MB. */
export function sizeTooLong(): said.Message {
    return new said.Message('units.size.too_long', 'the text is longer than any size is written in');
}

/** The number is that of a size, such as the 1.5 of 1.5 MB. A point stands before the decimals, and no comma. */
export function sizeNumber(): said.Message {
    return new said.Message('units.size.number', 'the number is not digits with at most one point between them');
}

/** The number is that of a size, such as the 1.5 of 1.5 MB. A point stands before the decimals. */
export function sizePlaces(): said.Message {
    return new said.Message('units.size.places', 'the number has more than 18 digits after its point');
}

/** It is said of a size such as 1.5 B. */
export function sizePartialByte(): said.Message {
    return new said.Message('units.size.partial_byte', 'a count of bytes has no fraction');
}

/** The symbols are those of units of bytes, and stay as they are. */
export function sizeUnit(): said.Message {
    return new said.Message('units.size.unit', 'the unit is none of B, kB, MB, GB, TB, PB, EB, KiB, MiB, GiB, TiB, PiB and EiB');
}

/** The unit is one such as KB. The symbols are those of units of bytes, and stay as they are. */
export function sizeAmbiguous(): said.Message {
    return new said.Message('units.size.ambiguous', 'the unit could mean thousands, 1024s or bits: write kB or KiB, MB or MiB, and so on');
}

/** The number is the most a program counts to. */
export function sizeTooLarge(): said.Message {
    return new said.Message('units.size.too_large', 'the size is more than 9223372036854775807 bytes');
}

/** The text is one that should be a length of time, such as 30m, or a rate, such as 5/m. */
export function timeEmpty(): said.Message {
    return new said.Message('units.time.empty', 'the text holds no length of time or rate');
}

/** The text is one that should be a length of time, such as 30m, or a rate, such as 5/m. */
export function timeTooLong(): said.Message {
    return new said.Message('units.time.too_long', 'the text is longer than any length of time or rate is written in');
}

/** The number is that of a length of time or a rate, such as the 30 of 30m. */
export function timeNumber(): said.Message {
    return new said.Message('units.time.number', 'the number is not decimal digits alone, with no sign and no point');
}

/** The symbols are those of units of time, and stay as they are. */
export function timeUnit(): said.Message {
    return new said.Message('units.time.unit', 'the unit is none of ms, s, m, h, d and w');
}

/** The unit is one such as M, which could be a minute or a month. The symbols stay as they are. */
export function timeAmbiguous(): said.Message {
    return new said.Message('units.time.ambiguous', 'the unit is written in another case and could mean another length: write ms, s, m, h, d or w');
}

/** The number is the most every language holds as a whole one. */
export function timeTooLarge(): said.Message {
    return new said.Message('units.time.too_large', 'the length of time is more than 9007199254740991 milliseconds');
}

/** A rate says how often something may be done, and 5/m is one, five in each minute. */
export function timeRate(): said.Message {
    return new said.Message('units.time.rate', 'a rate is a count, a slash and a unit, as 5/m');
}

/** A rate says how often something may be done, as 5/m does. */
export function timeZero(): said.Message {
    return new said.Message('units.time.zero', 'a rate counts at least one');
}

/** A rate says how often something may be done, as 5/m does. */
export function timeTooMany(): said.Message {
    return new said.Message('units.time.too_many', 'a rate counts at most 4294967295');
}

/** What is `size.unit` or `time.unit`. The symbol is the one of a unit that the text most likely meant, such as MB. */
export function meant(what: said.Message, symbol: string): said.Message {
    return new said.Message('units.meant', `${what.english}; did you mean \`${symbol}\`?`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('symbol', said.text(symbol)),
    ]);
}
