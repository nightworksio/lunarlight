// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * The line a reader found a fault on, and then the fault, a message of the reader's own that may hold what only whoever runs the program may read.
 *
 * `lines.on_line`
 */
export function onLine(line: number | bigint, fault: said.Message): said.Message {
    return new said.Message('lines.on_line', `line ${line}: ${fault.english}`, [
        said.publicly('line', said.whole(line)),
        said.publicly('fault', said.nested(fault.said)),
    ]);
}
