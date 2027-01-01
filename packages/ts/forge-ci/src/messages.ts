// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** It is said of what a forge was asked, or what it answered. */
export function reasonUnanswered(): said.Message {
    return new said.Message('forge.reason.unanswered', 'nothing answered');
}

/** The error is one of the messages under `reason`, or one around it. An annotation is a remark on a line of a file, which a check sends the forge. */
export function annotatedRefused(error: said.Message, sent: number | bigint): said.Message {
    return new said.Message('forge.annotated.refused', `${error.english}, after ${sent} annotations were sent`, [
        said.publicly('error', said.nested(error.said)),
        said.publicly('sent', said.whole(sent)),
    ]);
}
