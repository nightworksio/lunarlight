// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindEnd(): said.Sentence {
    return new said.Sentence('json.kind.end', 'the text ends before the value does');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindUnexpected(): said.Sentence {
    return new said.Sentence('json.kind.unexpected', 'a character stands where JSON allows none');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindNumber(): said.Sentence {
    return new said.Sentence('json.kind.number', 'a number is not written as JSON writes one');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindEscape(): said.Sentence {
    return new said.Sentence('json.kind.escape', 'a string holds a backslash that starts no escape');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindSurrogate(): said.Sentence {
    return new said.Sentence('json.kind.surrogate', 'an escape names half of a character');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindControl(): said.Sentence {
    return new said.Sentence('json.kind.control', 'a string holds a control character unescaped');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindTrailing(): said.Sentence {
    return new said.Sentence('json.kind.trailing', 'something follows the value');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindTooLarge(limit: number | bigint): said.Sentence {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Sentence('json.kind.too_large', 'the text is longer than 1 byte', given);
    }
    return new said.Sentence('json.kind.too_large', `the text is longer than ${limit} bytes`, given);
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindTooDeep(limit: number | bigint): said.Sentence {
    return new said.Sentence('json.kind.too_deep', `the text nests deeper than ${limit}`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/** An indent is the space before a line of JSON, once for each level the line is nested in. JSON is the name of a format and stays as it is. */
export function kindTooWide(limit: number | bigint): said.Sentence {
    return new said.Sentence('json.kind.too_wide', `an indent is wider than ${limit} spaces`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindNoPath(): said.Sentence {
    return new said.Sentence('json.kind.no_path', 'the path names no value');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindMismatch(): said.Sentence {
    return new said.Sentence('json.kind.mismatch', 'the path steps into a value of another kind');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindKeyExists(): said.Sentence {
    return new said.Sentence('json.kind.key_exists', 'the object has that key already');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindDuplicateKey(): said.Sentence {
    return new said.Sentence('json.kind.duplicate_key', 'the object has that key more than once');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindSpelling(): said.Sentence {
    return new said.Sentence('json.kind.spelling', 'the new value is not spelled as JSON spells one');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindRange(): said.Sentence {
    return new said.Sentence('json.kind.range', 'a replacement does not fit the text');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindRepeated(): said.Sentence {
    return new said.Sentence('json.kind.repeated', 'an object has a key more than once');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindOverflow(): said.Sentence {
    return new said.Sentence('json.kind.overflow', 'a number is past the largest double');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindInexact(): said.Sentence {
    return new said.Sentence('json.kind.inexact', 'an integer reads as a double written otherwise');
}

/** The text is one that was sent as JSON. JSON is the name of a format and stays as it is. */
export function kindNotAnObject(): said.Sentence {
    return new said.Sentence('json.kind.not_an_object', 'the value is no object');
}

/** JSON Pointer is the name of a way to write the path to a value in JSON, and the pointer is one. */
export function pointerTooLong(): said.Sentence {
    return new said.Sentence('json.pointer.too_long', 'the pointer is longer than is read');
}

/** JSON Pointer is the name of a way to write the path to a value in JSON, and the pointer is one. */
export function pointerTooDeep(): said.Sentence {
    return new said.Sentence('json.pointer.too_deep', 'the pointer is deeper than is read');
}

/** JSON Pointer is the name of a way to write the path to a value in JSON, and the pointer is one. The sign between accents stays as it is. */
export function pointerRooted(): said.Sentence {
    return new said.Sentence('json.pointer.rooted', 'a pointer is empty or starts with `/`');
}

/** JSON Pointer is the name of a way to write the path to a value in JSON, and the pointer is one. A token is a part of it, and the signs between accents stay as they are. */
export function pointerEscape(): said.Sentence {
    return new said.Sentence('json.pointer.escape', 'a `~` in a pointer is written `~0`, and a `/` in a token `~1`');
}

/** What is wrong is one of the messages under `pointer`. The bytes are those of the pointer, counted from 0. */
export function placedPointer(fault: said.Message, at: number | bigint): said.Message {
    return new said.Message('json.placed.pointer', `${fault.english}, at byte ${at}`, [
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('at', said.whole(at)),
    ]);
}
