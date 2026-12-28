// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The name is the one a text is found by. */
export function noName(): said.Message {
    return new said.Message('textmark.no_name', 'a text is marked with a name, and this one is empty');
}

/** The name is the one a text is found by. */
export function nameTooLong(most: number | bigint): said.Message {
    return new said.Message('textmark.name_too_long', `a name is ${most} bytes at most`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** The parts are pieces of one text, each marked with a name by itself. */
export function partOutOfPlace(): said.Message {
    return new said.Message('textmark.part_out_of_place', 'the parts to mark are in order, within the text and between its characters');
}
