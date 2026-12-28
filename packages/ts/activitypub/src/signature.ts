// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The target is the address a request was sent to. User information is a name and a password written before the host. */
export function target(): said.Message {
    return new said.Message('signature.target', "the request's target is not an absolute URI with a host and no user information");
}

/** It is said of a signature of a message sent over HTTP. The component is the name of a part of the message the receiver asks to be signed, such as a header's. */
export function refusedUncovered(component: string): said.Message {
    return new said.Message('signature.refused.uncovered', `the signature does not cover ${component}`, [
        said.publicly('component', said.text(component)),
    ]);
}

/** It is said of a signature of a message sent over HTTP. */
export function refusedEarly(): said.Message {
    return new said.Message('signature.refused.early', 'the signature was made later than now');
}

/** It is said of a signature of a message sent over HTTP. */
export function refusedExpired(): said.Message {
    return new said.Message('signature.refused.expired', 'the signature has expired');
}

/** Signature is the name of a header and stays as it is. */
export function draftUnsigned(): said.Message {
    return new said.Message('signature.draft.unsigned', 'the request carries no Signature header');
}

/** Signature is the name of a header and stays as it is. */
export function draftTooLong(most: number | bigint): said.Message {
    const given = [
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('signature.draft.too_long', 'the Signature header holds more than the 1 byte read', given);
    }
    return new said.Message('signature.draft.too_long', `the Signature header holds more than the ${most} bytes read`, given);
}

/** The field is the name of a header. */
export function draftMalformed(field: string): said.Message {
    return new said.Message('signature.draft.malformed', `the ${field} header is not in its form`, [
        said.publicly('field', said.text(field)),
    ]);
}

/** An algorithm is a way to sign. */
export function draftAlgorithm(): said.Message {
    return new said.Message('signature.draft.algorithm', 'the signature names an algorithm that is not read');
}

/** A signature lists the names of the headers it covers. */
export function draftTooMany(most: number | bigint): said.Message {
    const given = [
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('signature.draft.too_many', 'the signature covers more than the 1 name read', given);
    }
    return new said.Message('signature.draft.too_many', `the signature covers more than the ${most} names read`, given);
}

/** A signature lists the names of the headers it covers. A name in parentheses, such as `(created)`, is of something that is no header. */
export function draftComponent(): said.Message {
    return new said.Message('signature.draft.component', 'the signature covers a name in parentheses that is not known');
}

/** A signature lists the names of the headers it covers, and this one lists none. */
export function draftNothing(): said.Message {
    return new said.Message('signature.draft.nothing', 'the signature covers nothing');
}

/** A key is what a request is signed with, and its id the name it is known by. */
export function draftKeyId(): said.Message {
    return new said.Message('signature.draft.key_id', "the key's id cannot be written in a header");
}

/** The name is of a header, and whoever signed the request wrote it. */
export function draftMissing(name: string): said.Message {
    return new said.Message('signature.draft.missing', `the request has no ${name}, which the signature covers`, [
        said.privately('name', said.text(name)),
    ]);
}

/** The name is of a header, and whoever signed the request wrote it. */
export function draftBroken(name: string): said.Message {
    return new said.Message('signature.draft.broken', `the request's ${name} holds a line break, so it cannot be signed`, [
        said.privately('name', said.text(name)),
    ]);
}

/** A signature can say when it was made and when it expires, and cover both. Some names of an algorithm, a way to sign, are from before it could. */
export function draftLegacy(): said.Message {
    return new said.Message('signature.draft.legacy', 'the signature covers its own times under an algorithm name older than them');
}

/** It is said of a signature of a request. */
export function draftUndated(): said.Message {
    return new said.Message('signature.draft.undated', 'the signature covers no time it was made at');
}

/** A replay is a request somebody copied and sent again. */
export function draftStale(): said.Message {
    return new said.Message('signature.draft.stale', "the signature was made too long ago, so it is taken for a replay; check that the sender's clock and the receiver's are set right");
}

/** The digest is of the body of a message sent over HTTP, and is sent in a header of its own, the field. */
export function digestTooLong(most: number | bigint): said.Message {
    const given = [
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('signature.digest.too_long', 'the digest field is longer than 1 byte', given);
    }
    return new said.Message('signature.digest.too_long', `the digest field is longer than ${most} bytes`, given);
}

/** The digest is of the body of a message sent over HTTP, and is sent in a header of its own, the field. */
export function digestMalformed(): said.Message {
    return new said.Message('signature.digest.malformed', 'the digest field is not a dictionary of digests');
}

/** The digest is of the body of a message sent over HTTP, and is sent in a header of its own, the field. */
export function digestUnknown(): said.Message {
    return new said.Message('signature.digest.unknown', 'the digest field names no algorithm that is checked');
}

/** The digest is of the body of a message sent over HTTP. The algorithm is the name of the one it was made by, such as sha-256. */
export function digestMismatch(hash: string): said.Message {
    return new said.Message('signature.digest.mismatch', `the ${hash} digest is not the body's`, [
        said.publicly('hash', said.name(hash)),
    ]);
}
