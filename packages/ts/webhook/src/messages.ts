// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * What is a header or a field of the delivery, by the name the vendor gives it.
 *
 * `webhook.refused.missing`
 */
export function refusedMissing(what: string): said.Message {
    return new said.Message('webhook.refused.missing', `the delivery carries no ${what}`, [
        said.publicly('what', said.text(what)),
    ]);
}

/**
 * What is a header or a field of the delivery, by the name the vendor gives it.
 *
 * `webhook.refused.repeated`
 */
export function refusedRepeated(what: string): said.Message {
    return new said.Message('webhook.refused.repeated', `the delivery carries ${what} more than once`, [
        said.publicly('what', said.text(what)),
    ]);
}

/**
 * What is a header or a field of the delivery, by the name the vendor gives it.
 *
 * `webhook.refused.malformed`
 */
export function refusedMalformed(what: string): said.Message {
    return new said.Message('webhook.refused.malformed', `the delivery's ${what} is not in its form`, [
        said.publicly('what', said.text(what)),
    ]);
}

/**
 * A key checks the signature a delivery carries.
 *
 * `webhook.refused.wrong_signature`
 */
export function refusedWrongSignature(): said.Message {
    return new said.Message('webhook.refused.wrong_signature', 'no key verifies the delivery');
}

/**
 * The timing is one of the messages under `timing`, the end of this sentence.
 *
 * `webhook.refused.outside_tolerance`
 */
export function refusedOutsideTolerance(timing: said.Message): said.Message {
    return new said.Message('webhook.refused.outside_tolerance', `the delivery's time is not accepted: it ${timing.english}`, [
        said.publicly('timing', said.nested(timing.said)),
    ]);
}

/**
 * The same delivery came a second time.
 *
 * `webhook.refused.replayed`
 */
export function refusedReplayed(): said.Message {
    return new said.Message('webhook.refused.replayed', 'the delivery was accepted before');
}

/**
 * A delivery that carries no id of its own cannot be told from another.
 *
 * `webhook.refused.unidentified`
 */
export function refusedUnidentified(): said.Message {
    return new said.Message('webhook.refused.unidentified', 'nothing signed in the delivery says which delivery it is');
}

/**
 * The reason is what the store of accepted deliveries said, such as a database.
 *
 * `webhook.refused.unkept`
 */
export function refusedUnkept(reason: said.Message): said.Message {
    return new said.Message('webhook.refused.unkept', `whether the delivery was accepted before could not be kept: ${reason.english}`, [
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/**
 * The program was given none.
 *
 * `webhook.refused.no_key`
 */
export function refusedNoKey(): said.Message {
    return new said.Message('webhook.refused.no_key', 'there is no key to verify the delivery with');
}

/**
 * Each vendor writes its keys in a form of its own.
 *
 * `webhook.refused.unusable_key`
 */
export function refusedUnusableKey(): said.Message {
    return new said.Message('webhook.refused.unusable_key', 'a key is not written the way this vendor writes its keys');
}

/**
 * The delivery says which key signed it.
 *
 * `webhook.refused.unknown_key`
 */
export function refusedUnknownKey(): said.Message {
    return new said.Message('webhook.refused.unknown_key', 'the delivery names a key that is not known here');
}

/**
 * The address is the URL the delivery was sent to, which some vendors sign.
 *
 * `webhook.refused.unaddressed`
 */
export function refusedUnaddressed(): said.Message {
    return new said.Message('webhook.refused.unaddressed', 'the vendor signs the address it sends to, which was not given');
}

/**
 * The token is a signed text, a JSON Web Token, that says who sent the delivery.
 *
 * `webhook.refused.algorithm`
 */
export function refusedAlgorithm(): said.Message {
    return new said.Message('webhook.refused.algorithm', 'the token is signed with an algorithm that is not accepted');
}

/**
 * The header is the first part of the token, whose members say how it is signed.
 *
 * `webhook.refused.critical`
 */
export function refusedCritical(): said.Message {
    return new said.Message('webhook.refused.critical', 'the token marks a member of its header as critical, an extension that is not understood');
}

/**
 * RSA is the name of a kind of key and stays as it is; the rules are the program's own.
 *
 * `webhook.refused.unfit_key`
 */
export function refusedUnfitKey(): said.Message {
    return new said.Message('webhook.refused.unfit_key', 'the key the token names is not one for its algorithm, or is shorter than the RSA keys the rules take');
}

/**
 * The token says who made it.
 *
 * `webhook.refused.wrong_issuer`
 */
export function refusedWrongIssuer(): said.Message {
    return new said.Message('webhook.refused.wrong_issuer', 'the token was issued by someone else');
}

/**
 * The token says who it was made for.
 *
 * `webhook.refused.wrong_audience`
 */
export function refusedWrongAudience(): said.Message {
    return new said.Message('webhook.refused.wrong_audience', 'the token was issued for someone else');
}

/**
 * The account is one of the vendor's, which the token was asked for.
 *
 * `webhook.refused.wrong_account`
 */
export function refusedWrongAccount(): said.Message {
    return new said.Message('webhook.refused.wrong_account', 'the token was issued to another account');
}

/**
 * The token belongs to one attempt to sign in.
 *
 * `webhook.refused.wrong_nonce`
 */
export function refusedWrongNonce(): said.Message {
    return new said.Message('webhook.refused.wrong_nonce', 'the token was issued for another sign-in');
}

/**
 * The program asks for a recent sign-in.
 *
 * `webhook.refused.stale_sign_in`
 */
export function refusedStaleSignIn(): said.Message {
    return new said.Message('webhook.refused.stale_sign_in', 'the token says the user signed in longer ago than is accepted');
}

/**
 * A claim is a thing the token says, by its name in the token, such as sub.
 *
 * `webhook.refused.wrong_claim`
 */
export function refusedWrongClaim(what: string): said.Message {
    return new said.Message('webhook.refused.wrong_claim', `the token carries no accepted value of the claim ${what}`, [
        said.publicly('what', said.text(what)),
    ]);
}

/**
 * Its time is too long ago.
 *
 * `webhook.timing.expired`
 */
export function timingExpired(): said.Message {
    return new said.Message('webhook.timing.expired', 'was signed too long ago, or has expired');
}

/**
 * It holds from a later time.
 *
 * `webhook.timing.not_yet`
 */
export function timingNotYet(): said.Message {
    return new said.Message('webhook.timing.not_yet', 'is not valid yet');
}

/**
 * Its time is later than that of the machine that read it.
 *
 * `webhook.timing.issued_ahead`
 */
export function timingIssuedAhead(): said.Message {
    return new said.Message('webhook.timing.issued_ahead', 'was signed or issued ahead of this clock');
}

/**
 * Its two times are in the wrong order.
 *
 * `webhook.timing.backward`
 */
export function timingBackward(): said.Message {
    return new said.Message('webhook.timing.backward', 'expires before it was issued');
}

/**
 * The time from its issue to its end is too long.
 *
 * `webhook.timing.too_long`
 */
export function timingTooLong(): said.Message {
    return new said.Message('webhook.timing.too_long', 'is valid for longer than is accepted');
}

/**
 * The time it ends is missing.
 *
 * `webhook.timing.no_expiry`
 */
export function timingNoExpiry(): said.Message {
    return new said.Message('webhook.timing.no_expiry', 'says no time it expires');
}

/**
 * The time it was made is missing.
 *
 * `webhook.timing.no_issue`
 */
export function timingNoIssue(): said.Message {
    return new said.Message('webhook.timing.no_issue', 'says no time it was issued');
}

/**
 * Times are written as a count of seconds since the start of 1970.
 *
 * `webhook.timing.not_whole`
 */
export function timingNotWhole(): said.Message {
    return new said.Message('webhook.timing.not_whole', 'says a time that is not a whole number of seconds from 1970');
}

/**
 * The words are those of the store of accepted deliveries, such as a database.
 *
 * `webhook.seen.failed`
 */
export function seenFailed(reason: string): said.Message {
    return new said.Message('webhook.seen.failed', reason, [
        said.privately('reason', said.text(reason)),
    ]);
}

/**
 * Under this scheme a delivery carries a token and no signature.
 *
 * `webhook.unsigned.presented`
 */
export function unsignedPresented(): said.Message {
    return new said.Message('webhook.unsigned.presented', 'the scheme signs nothing');
}

/**
 * A key is a shared secret or a private key.
 *
 * `webhook.unsigned.wrong_key`
 */
export function unsignedWrongKey(): said.Message {
    return new said.Message('webhook.unsigned.wrong_key', 'the key is not of the kind the scheme signs with');
}

/**
 * It is not written as the scheme writes keys.
 *
 * `webhook.unsigned.unusable_key`
 */
export function unsignedUnusableKey(): said.Message {
    return new said.Message('webhook.unsigned.unusable_key', 'the key cannot be used');
}

/**
 * The address is the URL the delivery is sent to.
 *
 * `webhook.unsigned.unaddressed`
 */
export function unsignedUnaddressed(): said.Message {
    return new said.Message('webhook.unsigned.unaddressed', 'the scheme signs the address, and none was given');
}

/**
 * The id is that of the delivery.
 *
 * `webhook.unsigned.no_id`
 */
export function unsignedNoId(): said.Message {
    return new said.Message('webhook.unsigned.no_id', 'the scheme signs an id, and none that can be signed was given');
}

/**
 * A key may have an id it is known by.
 *
 * `webhook.unsigned.no_key_id`
 */
export function unsignedNoKeyId(): said.Message {
    return new said.Message('webhook.unsigned.no_key_id', 'the scheme signs the id of the key, and the key has none');
}

/**
 * Times are counted from the start of 1970.
 *
 * `webhook.unsigned.time`
 */
export function unsignedTime(): said.Message {
    return new said.Message('webhook.unsigned.time', 'the time is before 1970');
}

/**
 * A signature is bytes, which are no text.
 *
 * `webhook.unsigned.encoding`
 */
export function unsignedEncoding(): said.Message {
    return new said.Message('webhook.unsigned.encoding', 'the scheme writes its signature as text');
}

/**
 * The label is what stands before a signature in its header.
 *
 * `webhook.unsigned.label`
 */
export function unsignedLabel(): said.Message {
    return new said.Message('webhook.unsigned.label', 'the scheme names its signatures by a label no delivery can carry');
}

/**
 * A header is a line of an HTTP request.
 *
 * `webhook.unsigned.unwritable`
 */
export function unsignedUnwritable(): said.Message {
    return new said.Message('webhook.unsigned.unwritable', 'a header it would write cannot be written as one header');
}
