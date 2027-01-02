// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** It is said of a list of tabs, of which one always shows. */
export function kindEmpty(): said.Message {
    return new said.Message('parts.kind.empty', 'the list has nothing in it');
}

/** A key is the text a row of a list is known by. */
export function kindTwice(): said.Message {
    return new said.Message('parts.kind.twice', 'a key is in the list twice');
}

/** A row is one line of a list on a page. */
export function kindMany(): said.Message {
    return new said.Message('parts.kind.many', 'the list has more rows than are held');
}

/** What is a message of its own, such as that a key is in the list twice, and the place the number of the row it is about, counted from 0. */
export function placed(what: said.Message, place: number | bigint): said.Message {
    return new said.Message('parts.placed', `${what.english}, at ${place}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('place', said.whole(place)),
    ]);
}
