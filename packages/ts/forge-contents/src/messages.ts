// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** It is said of what a forge was asked, or what it answered. */
export function reasonUnanswered(): said.Message {
    return new said.Message('forge.reason.unanswered', 'nothing answered');
}

/** A function says what each file of a write holds, and failed for the one at the path. */
export function writeUntold(path: string): said.Message {
    return new said.Message('forge.write.untold', `what \`${path}\` should hold was not told`, [
        said.publicly('path', said.text(path)),
    ]);
}

/** The error is one of the messages under `reason`, or one around it. The commits are those a write of many files made before it was refused. */
export function writeRefused(error: said.Message, commits: number | bigint): said.Message {
    return new said.Message('forge.write.refused', `${error.english}, after ${commits} commits were made`, [
        said.publicly('error', said.nested(error.said)),
        said.publicly('commits', said.whole(commits)),
    ]);
}
