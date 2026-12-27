// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** A glob is a pattern of the paths of files, such as `*.rs`. */
export function kindTooLong(length: number | bigint, most: number | bigint): said.Message {
    const given = [
        said.publicly('length', said.whole(length)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(length) === '1' && String(most) === '1') {
        return new said.Message('glob.kind.too_long', `the glob is ${length} byte long, and at most ${most} is read`, given);
    }
    if (String(length) === '1') {
        return new said.Message('glob.kind.too_long', `the glob is ${length} byte long, and at most ${most} are read`, given);
    }
    if (String(most) === '1') {
        return new said.Message('glob.kind.too_long', `the glob is ${length} bytes long, and at most ${most} is read`, given);
    }
    return new said.Message('glob.kind.too_long', `the glob is ${length} bytes long, and at most ${most} are read`, given);
}

/** A glob is a pattern of the paths of files, such as `*.rs`. It is said of the glob, or of a path held to stay below a directory. */
export function kindAbsolute(): said.Message {
    return new said.Message('glob.kind.absolute', 'it starts at the root of a file system, not below it');
}

/** A glob is a pattern of the paths of files, such as `*.rs`. It is said of the glob, or of a path held to stay below a directory. A segment is a part between two slashes. */
export function kindParent(): said.Message {
    return new said.Message('glob.kind.parent', 'a segment of it is `..`, which climbs out of its root');
}

/** A glob is a pattern of the paths of files, such as `*.rs`. It is said of the glob, or of a path held to stay below a directory. */
export function kindBackslash(): said.Message {
    return new said.Message('glob.kind.backslash', 'it holds a `\\`, which one file system reads as a separator and another does not');
}

/** A glob is a pattern of the paths of files, such as `*.rs`. A class is a list of characters a glob takes at one place, such as `[abc]`. */
export function kindUnclosed(): said.Message {
    return new said.Message('glob.kind.unclosed', 'a class of it opens with `[` and never closes');
}

/** A glob is a pattern of the paths of files, such as `*.rs`. A class is a list of characters a glob takes at one place, such as `[abc]`. */
export function kindBackward(): said.Message {
    return new said.Message('glob.kind.backward', 'a range of a class of it ends below where it starts, and holds nothing');
}

/** A glob is a pattern of the paths of files, such as `*.rs`. A slot is a place of a glob with a name, such as `{to}`, which takes a text. `word` is the one form a slot can be written with. */
export function kindUnknownForm(at: number | bigint): said.Message {
    return new said.Message('glob.kind.unknown_form', `a slot of it at byte ${at} is written with a form other than \`word\``, [
        said.publicly('at', said.whole(at)),
    ]);
}

/** A glob is a pattern of the paths of files, such as `*.rs`. A class is a list of characters a glob takes at one place, such as `[abc]`. */
export function kindUnfilled(): said.Message {
    return new said.Message('glob.kind.unfilled', 'a `?`, a class or a word of the glob has no text to be written back with');
}

/** A glob is a pattern of the paths of files, such as `*.rs`. A wildcard is a sign of a glob that stands for any text, such as `*`. */
export function kindSlash(): said.Message {
    return new said.Message('glob.kind.slash', 'a text given a wildcard within a segment holds a `/`');
}

/** A glob is a pattern of the paths of files, such as `*.rs`. A slot is a place of a glob with a name, such as `{to}`, which takes a text. */
export function kindSlotTooLong(length: number | bigint, most: number | bigint): said.Message {
    const given = [
        said.publicly('length', said.whole(length)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(length) === '1') {
        return new said.Message('glob.kind.slot_too_long', `a text given a slot is ${length} byte long, and a slot takes at most ${most}`, given);
    }
    return new said.Message('glob.kind.slot_too_long', `a text given a slot is ${length} bytes long, and a slot takes at most ${most}`, given);
}

/** A glob is a pattern of the paths of files, such as `*.rs`. A wildcard is a sign of a glob that stands for any text, such as `*`. */
export function kindUntaken(): said.Message {
    return new said.Message('glob.kind.untaken', 'a text given a wildcard of the glob is not one it takes');
}
