// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** A duration is a length of time, written such as `PT1H30M`. ISO 8601 is the standard that says how. */
export function durationSyntax(): said.Message {
    return new said.Message('jsonld.duration.syntax', 'the text is not written as ISO 8601 writes a duration');
}

/** A duration is a length of time, written such as `PT1H30M`. */
export function durationCalendar(): said.Message {
    return new said.Message('jsonld.duration.calendar', 'the duration counts years or months, which have no one length');
}

/** A duration is a length of time, written such as `PT1H30M`. */
export function durationTooLong(): said.Message {
    return new said.Message('jsonld.duration.too_long', 'the duration is longer than is read');
}

/** A page of a site is read for the data it holds for machines. */
export function stopTooLarge(most: number | bigint): said.Message {
    const given = [
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('jsonld.stop.too_large', `the page is larger than ${most} byte`, given);
    }
    return new said.Message('jsonld.stop.too_large', `the page is larger than ${most} bytes`, given);
}

/** A page of a site is read for the data it holds for machines. An element of a page may hold other elements. */
export function stopTooDeep(most: number | bigint): said.Message {
    return new said.Message('jsonld.stop.too_deep', `the page nests its elements deeper than ${most}`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** A page of a site is read for the data it holds for machines. A tag is what opens or closes an element. */
export function stopSyntax(): said.Message {
    return new said.Message('jsonld.stop.syntax', 'the page ends inside a tag');
}
