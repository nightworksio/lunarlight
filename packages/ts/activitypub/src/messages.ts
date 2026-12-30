// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The document is JSON another server wrote. */
export function kindTooLarge(): said.Message {
    return new said.Message('activitypub.kind.too_large', 'the document is longer than is read');
}

/** The document is JSON another server wrote, whose lists and objects stand within each other. */
export function kindTooDeep(): said.Message {
    return new said.Message('activitypub.kind.too_deep', 'the document nests deeper than is read');
}

/** The document is what another server wrote. */
export function kindNotJson(): said.Message {
    return new said.Message('activitypub.kind.not_json', 'the document is not JSON');
}

/** The document is JSON another server wrote. A key is the name of a value in it. */
export function kindRepeated(): said.Message {
    return new said.Message('activitypub.kind.repeated', 'the document has an object with a key more than once');
}

/** The document is JSON another server wrote. */
export function kindNotObject(): said.Message {
    return new said.Message('activitypub.kind.not_object', 'the document is not a JSON object');
}

/** The document is JSON another server wrote. Activity Streams is the name of the vocabulary it has to name, and its context the address of that. */
export function kindContext(): said.Message {
    return new said.Message('activitypub.kind.context', 'the document does not name the Activity Streams context');
}

/** The document is JSON another server wrote, and a member a value in it with its name. */
export function kindMissing(): said.Message {
    return new said.Message('activitypub.kind.missing', 'the document lacks a member that is read');
}

/** The document is JSON another server wrote, and a member a value in it with its name. */
export function kindShape(): said.Message {
    return new said.Message('activitypub.kind.shape', 'the document has a member that is not of the type it must be');
}

/** An id is the address by which servers name an actor or an activity. */
export function kindBadId(): said.Message {
    return new said.Message('activitypub.kind.bad_id', 'the id is not an HTTPS URL naming a host, written as a URL parser writes it');
}

/** The document is JSON another server wrote. An actor is somebody with an account, and the key what it signs with. */
export function kindMisnamed(): said.Message {
    return new said.Message('activitypub.kind.misnamed', "the document is not the one it was fetched as, or names another actor as the key's owner");
}

/** The document is JSON another server wrote. An actor is somebody with an account. */
export function kindNotActor(): said.Message {
    return new said.Message('activitypub.kind.not_actor', "the document is not an actor's");
}

/** The document is JSON another server wrote. The key is what an actor signs with, and the id its address. */
export function kindNoKey(): said.Message {
    return new said.Message('activitypub.kind.no_key', 'the document holds no key under the id asked for');
}

/** PEM is a way to write a key as text. */
export function kindBadKey(): said.Message {
    return new said.Message('activitypub.kind.bad_key', "the key's PEM is not a public key that is read");
}

/** An actor is somebody with an account, and the key what it signs with. */
export function kindUnconfirmed(): said.Message {
    return new said.Message('activitypub.kind.unconfirmed', 'the actor the key names as its owner does not list the key');
}

/** An inbox is the address an actor takes activities at, and an origin the scheme, host and port of an address. */
export function kindNoInbox(): said.Message {
    return new said.Message('activitypub.kind.no_inbox', 'the actor names no inbox on its own origin');
}

/** `ActivityPub` JSON is the kind of answer that was asked for. */
export function kindNotActivityJson(): said.Message {
    return new said.Message('activitypub.kind.not_activity_json', 'the server did not answer the document as ActivityPub JSON');
}

/** The status of the answer, a number, follows it. */
export function kindStatus(): said.Message {
    return new said.Message('activitypub.kind.status', 'the server did not answer with a success');
}

/** A delivery is a request that brings an activity to an inbox, signed by its sender. */
export function kindMisdirected(): said.Message {
    return new said.Message('activitypub.kind.misdirected', 'the delivery was signed for another host');
}

/** An algorithm is a way to sign. A delivery is a request that brings an activity to an inbox. */
export function kindAlgorithm(): said.Message {
    return new said.Message('activitypub.kind.algorithm', "the signature names an algorithm no actor's key is used with, or the key is of a kind no delivery is signed with");
}

/** A delivery is a request that brings an activity to an inbox. Its digest is a short value worked out from its body, by which a change is seen. The reason is a message of its own. */
export function kindDigest(reason: said.Message): said.Message {
    return new said.Message('activitypub.kind.digest', `the delivery's digest does not name its body: ${reason.english}`, [
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/** A delivery is a request that brings an activity to an inbox, signed by its sender. */
export function kindForged(): said.Message {
    return new said.Message('activitypub.kind.forged', "the delivery's signature is not the key's");
}

/** A delivery is a request that brings an activity to an inbox, signed by its sender. The key is what the sender signs with. */
export function kindKeyless(): said.Message {
    return new said.Message('activitypub.kind.keyless', "the delivery's signature names no key");
}

/** An activity is what an actor, somebody with an account, did. An origin is the scheme, host and port of an address. */
export function kindImpersonated(): said.Message {
    return new said.Message('activitypub.kind.impersonated', 'the activity names an actor other than the owner of the key that signed it, or has its id on another origin');
}

/** A delivery is a request that brings an activity to an inbox, signed by its sender. */
export function kindSignature(): said.Message {
    return new said.Message('activitypub.kind.signature', "the delivery's signature is refused");
}

/** The resource is what somebody looks for, an account such as `acct:user@host` or an address. */
export function kindBadResource(): said.Message {
    return new said.Message('activitypub.kind.bad_resource', 'the resource is neither an account nor a URL that is read');
}

/** `WebFinger` is the name of the standard a server is asked by for the address of an account. */
export function kindNoActor(): said.Message {
    return new said.Message('activitypub.kind.no_actor', 'the WebFinger answer names no ActivityPub actor');
}

/** `NodeInfo` is the name of the standard a server says by what it is, and a schema a version of the form it says it in. */
export function kindNoSchema(): said.Message {
    return new said.Message('activitypub.kind.no_schema', 'the NodeInfo discovery lists no schema that is read');
}

/** What is one of the messages under `kind`, and says that a document is longer than is read. */
export function partLimit(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('activitypub.part.limit', `${what.english}, which is 1 byte`, given);
    }
    return new said.Message('activitypub.part.limit', `${what.english}, which is ${most} bytes`, given);
}

/** What is one of the messages under `kind`. The status is the number a server answers with. */
export function partStatus(what: said.Message, status: number | bigint): said.Message {
    return new said.Message('activitypub.part.status', `${what.english} (${status})`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('status', said.whole(status)),
    ]);
}

/** What is one of the messages under `kind`, and says that a signature is refused. The reason is a message of its own. */
export function partSignature(what: said.Message, reason: said.Message): said.Message {
    return new said.Message('activitypub.part.signature', `${what.english}: ${reason.english}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/** The implementation is the library that signs and checks. It ends a message that says a signature is refused. */
export function signatureCrypto(): said.Message {
    return new said.Message('activitypub.signature.crypto', 'the implementation refused the key');
}

/** A delivery is a request that brings an activity to an inbox. It ends a message that says a signature is refused. */
export function signatureKind(): said.Message {
    return new said.Message('activitypub.signature.kind', 'the key is of a kind no delivery is signed with');
}

/** An algorithm is a way to sign, and a signature names the one it was made by. It ends a message that says a signature is refused. */
export function signatureAlgorithm(): said.Message {
    return new said.Message('activitypub.signature.algorithm', "the signature's algorithm does not name the algorithm its key is used with");
}
