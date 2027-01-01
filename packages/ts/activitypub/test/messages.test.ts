// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';
import * as signature from '../src/signature.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.kindTooLarge(),
        'the document is longer than is read',
        'activitypub.kind.too_large',
        {},
    ],
    [
        messages.kindTooDeep(),
        'the document nests deeper than is read',
        'activitypub.kind.too_deep',
        {},
    ],
    [
        messages.kindKeyless(),
        "the delivery's signature names no key",
        'activitypub.kind.keyless',
        {},
    ],
    [messages.kindNotJson(), 'the document is not JSON', 'activitypub.kind.not_json', {}],
    [
        messages.kindRepeated(),
        'the document has an object with a key more than once',
        'activitypub.kind.repeated',
        {},
    ],
    [
        messages.kindNotObject(),
        'the document is not a JSON object',
        'activitypub.kind.not_object',
        {},
    ],
    [
        messages.kindContext(),
        'the document does not name the Activity Streams context',
        'activitypub.kind.context',
        {},
    ],
    [
        messages.kindMissing(),
        'the document lacks a member that is read',
        'activitypub.kind.missing',
        {},
    ],
    [
        messages.kindShape(),
        'the document has a member that is not of the type it must be',
        'activitypub.kind.shape',
        {},
    ],
    [
        messages.kindBadId(),
        'the id is not an HTTPS URL naming a host, written as a URL parser writes it',
        'activitypub.kind.bad_id',
        {},
    ],
    [
        messages.kindMisnamed(),
        "the document is not the one it was fetched as, or names another actor as the key's owner",
        'activitypub.kind.misnamed',
        {},
    ],
    [messages.kindNotActor(), "the document is not an actor's", 'activitypub.kind.not_actor', {}],
    [
        messages.kindNoKey(),
        'the document holds no key under the id asked for',
        'activitypub.kind.no_key',
        {},
    ],
    [
        messages.kindBadKey(),
        "the key's PEM is not a public key that is read",
        'activitypub.kind.bad_key',
        {},
    ],
    [
        messages.kindUnconfirmed(),
        'the actor the key names as its owner does not list the key',
        'activitypub.kind.unconfirmed',
        {},
    ],
    [
        messages.kindNoInbox(),
        'the actor names no inbox on its own origin',
        'activitypub.kind.no_inbox',
        {},
    ],
    [
        messages.kindNotActivityJson(),
        'the server did not answer the document as ActivityPub JSON',
        'activitypub.kind.not_activity_json',
        {},
    ],
    [
        messages.kindStatus(),
        'the server did not answer with a success',
        'activitypub.kind.status',
        {},
    ],
    [
        messages.kindMisdirected(),
        'the delivery was signed for another host',
        'activitypub.kind.misdirected',
        {},
    ],
    [
        messages.kindAlgorithm(),
        "the signature names an algorithm no actor's key is used with, or the key is of a kind no delivery is signed with",
        'activitypub.kind.algorithm',
        {},
    ],
    [
        messages.kindDigest(within),
        "the delivery's digest does not name its body: within",
        'activitypub.kind.digest',
        { reason: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.kindForged(),
        "the delivery's signature is not the key's",
        'activitypub.kind.forged',
        {},
    ],
    [
        messages.kindImpersonated(),
        'the activity names an actor other than the owner of the key that signed it, or has its id on another origin',
        'activitypub.kind.impersonated',
        {},
    ],
    [
        messages.kindSignature(),
        "the delivery's signature is refused",
        'activitypub.kind.signature',
        {},
    ],
    [
        messages.kindBadResource(),
        'the resource is neither an account nor a URL that is read',
        'activitypub.kind.bad_resource',
        {},
    ],
    [
        messages.kindNoActor(),
        'the WebFinger answer names no ActivityPub actor',
        'activitypub.kind.no_actor',
        {},
    ],
    [
        messages.kindNoSchema(),
        'the NodeInfo discovery lists no schema that is read',
        'activitypub.kind.no_schema',
        {},
    ],
    [
        messages.partLimit(within, 1),
        'within, which is 1 byte',
        'activitypub.part.limit',
        { what: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.partLimit(within, 2),
        'within, which is 2 bytes',
        'activitypub.part.limit',
        { what: { id: 'acme.within', arguments: {} }, most: 2 },
    ],
    [
        messages.partStatus(within, 3),
        'within (3)',
        'activitypub.part.status',
        { what: { id: 'acme.within', arguments: {} }, status: 3 },
    ],
    [
        messages.signatureCrypto(),
        'the implementation refused the key',
        'activitypub.signature.crypto',
        {},
    ],
    [
        messages.signatureKind(),
        'the key is of a kind no delivery is signed with',
        'activitypub.signature.kind',
        {},
    ],
    [
        messages.signatureAlgorithm(),
        "the signature's algorithm does not name the algorithm its key is used with",
        'activitypub.signature.algorithm',
        {},
    ],
    [
        signature.target(),
        "the request's target is not an absolute URI with a host and no user information",
        'signature.target',
        {},
    ],
    [
        signature.refusedUncovered('x-component'),
        'the signature does not cover x-component',
        'signature.refused.uncovered',
        { component: 'x-component' },
    ],
    [
        signature.shownTooLong('x-field', 1),
        'the x-field field holds more than the 1 byte read',
        'signature.shown.too_long',
        { field: 'x-field', most: 1 },
    ],
    [
        signature.shownAlgorithm(),
        "the signature names another algorithm than its key's",
        'signature.shown.algorithm',
        {},
    ],
    [signature.shownUnnonced(), 'the signature carries no nonce', 'signature.shown.unnonced', {}],
    [
        signature.refusedEarly(),
        'the signature was made later than now',
        'signature.refused.early',
        {},
    ],
    [signature.refusedExpired(), 'the signature has expired', 'signature.refused.expired', {}],
    [
        signature.draftUnsigned(),
        'the request carries no Signature header',
        'signature.draft.unsigned',
        {},
    ],
    [
        signature.draftTooLong(1),
        'the Signature header holds more than the 1 byte read',
        'signature.draft.too_long',
        { most: 1 },
    ],
    [
        signature.draftTooLong(2),
        'the Signature header holds more than the 2 bytes read',
        'signature.draft.too_long',
        { most: 2 },
    ],
    [
        signature.draftMalformed('x-field'),
        'the x-field header is not in its form',
        'signature.draft.malformed',
        { field: 'x-field' },
    ],
    [
        signature.draftAlgorithm(),
        'the signature names an algorithm that is not read',
        'signature.draft.algorithm',
        {},
    ],
    [
        signature.draftTooMany(1),
        'the signature covers more than the 1 name read',
        'signature.draft.too_many',
        { most: 1 },
    ],
    [
        signature.draftTooMany(2),
        'the signature covers more than the 2 names read',
        'signature.draft.too_many',
        { most: 2 },
    ],
    [
        signature.draftComponent(),
        'the signature covers a name in parentheses that is not known',
        'signature.draft.component',
        {},
    ],
    [signature.draftNothing(), 'the signature covers nothing', 'signature.draft.nothing', {}],
    [
        signature.draftKeyId(),
        "the key's id cannot be written in a header",
        'signature.draft.key_id',
        {},
    ],
    [
        signature.draftMissing('x-name'),
        'the request has no x-name, which the signature covers',
        'signature.draft.missing',
        { name: null },
    ],
    [
        signature.draftBroken('x-name'),
        "the request's x-name holds a line break, so it cannot be signed",
        'signature.draft.broken',
        { name: null },
    ],
    [
        signature.draftLegacy(),
        'the signature covers its own times under an algorithm name older than them',
        'signature.draft.legacy',
        {},
    ],
    [
        signature.draftUndated(),
        'the signature covers no time it was made at',
        'signature.draft.undated',
        {},
    ],
    [
        signature.draftStale(),
        "the signature was made too long ago, so it is taken for a replay; check that the sender's clock and the receiver's are set right",
        'signature.draft.stale',
        {},
    ],
    [
        signature.digestTooLong(1),
        'the digest field is longer than 1 byte',
        'signature.digest.too_long',
        { most: 1 },
    ],
    [
        signature.digestTooLong(2),
        'the digest field is longer than 2 bytes',
        'signature.digest.too_long',
        { most: 2 },
    ],
    [
        signature.digestMalformed(),
        'the digest field is not a dictionary of digests',
        'signature.digest.malformed',
        {},
    ],
    [
        signature.digestUnknown(),
        'the digest field names no algorithm that is checked',
        'signature.digest.unknown',
        {},
    ],
    [
        signature.digestMismatch('n-hash'),
        "the n-hash digest is not the body's",
        'signature.digest.mismatch',
        { hash: 'n-hash' },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
