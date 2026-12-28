// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The text is the base, or one of the two versions made of it. */
export function kindTooManyLines(): said.Message {
    return new said.Message('merge.kind.too_many_lines', 'a text has more lines than are merged');
}

/** A side is one of the two versions made of the base, the text they both began from. */
export function kindTooManyEdits(): said.Message {
    return new said.Message('merge.kind.too_many_edits', 'a side differs from the base by more lines than are merged');
}

/** What is one of the messages under `kind`. The version is one of the names `base`, `ours` and `theirs`, for the text both began from and the two made of it, and stays as it is. */
export function partOf(version: string, what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('version', said.name(version)),
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('merge.part.of', `${version}: ${what.english}, which is 1 line`, given);
    }
    return new said.Message('merge.part.of', `${version}: ${what.english}, which is ${most} lines`, given);
}
