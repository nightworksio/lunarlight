// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * A duration is a length of time, written such as `PT1H30M`. ISO 8601 is the standard that says how.
 *
 * `jsonld.duration.syntax`
 */
export function durationSyntax(): said.Message {
    return new said.Message('jsonld.duration.syntax', 'the text is not written as ISO 8601 writes a duration');
}

/**
 * A duration is a length of time, written such as `PT1H30M`.
 *
 * `jsonld.duration.calendar`
 */
export function durationCalendar(): said.Message {
    return new said.Message('jsonld.duration.calendar', 'the duration counts years or months, which have no one length');
}

/**
 * A duration is a length of time, written such as `PT1H30M`.
 *
 * `jsonld.duration.too_long`
 */
export function durationTooLong(): said.Message {
    return new said.Message('jsonld.duration.too_long', 'the duration is longer than is read');
}

/**
 * A page of a site is read for the data it holds for machines.
 *
 * `jsonld.stop.too_large`
 */
export function stopTooLarge(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('jsonld.stop.too_large', `the page is larger than ${limit} byte`, given);
    }
    return new said.Message('jsonld.stop.too_large', `the page is larger than ${limit} bytes`, given);
}

/**
 * A page of a site is read for the data it holds for machines. An element of a page may hold other elements.
 *
 * `jsonld.stop.too_deep`
 */
export function stopTooDeep(limit: number | bigint): said.Message {
    return new said.Message('jsonld.stop.too_deep', `the page nests its elements deeper than ${limit}`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/**
 * A page of a site is read for the data it holds for machines. A tag is what opens or closes an element.
 *
 * `jsonld.stop.syntax`
 */
export function stopSyntax(): said.Message {
    return new said.Message('jsonld.stop.syntax', 'the page ends inside a tag');
}

/**
 * What is one of the messages under `stop`. The byte is where in the page it is, counted from 0.
 *
 * `jsonld.at.byte`
 */
export function atByte(what: said.Message, byte: number | bigint): said.Message {
    return new said.Message('jsonld.at.byte', `${what.english}, at byte ${byte}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('byte', said.whole(byte)),
    ]);
}
