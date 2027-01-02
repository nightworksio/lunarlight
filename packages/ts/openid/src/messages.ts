// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** What is the token, or a part of it, by its name in the protocol. */
export function refusedMalformed(what: string): said.Message {
    return new said.Message('openid.refused.malformed', `the ${what} is not in its form`, [
        said.publicly('what', said.text(what)),
    ]);
}

/** A key checks the signature a token carries. */
export function refusedWrongSignature(): said.Message {
    return new said.Message('openid.refused.wrong_signature', 'no key verifies the token');
}

/** The timing is one of the messages under `timing`, the end of this sentence. */
export function refusedOutsideTolerance(timing: said.Message): said.Message {
    return new said.Message('openid.refused.outside_tolerance', `the token's time is not accepted: it ${timing.english}`, [
        said.publicly('timing', said.nested(timing.said)),
    ]);
}

/** The keys are the issuer's, published as a JSON Web Key Set. */
export function refusedUnusableKey(): said.Message {
    return new said.Message('openid.refused.unusable_key', "a key is not written the way the issuer's keys are written");
}

/** The token says which key signed it. */
export function refusedUnknownKey(): said.Message {
    return new said.Message('openid.refused.unknown_key', 'the token names a key that is not known here');
}

/** The token is a signed text, a JSON Web Token, that says who presented it. */
export function refusedAlgorithm(): said.Message {
    return new said.Message('openid.refused.algorithm', 'the token is signed with an algorithm that is not accepted');
}

/** The header is the first part of the token, whose members say how it is signed. */
export function refusedCritical(): said.Message {
    return new said.Message('openid.refused.critical', 'the token marks a member of its header as critical, an extension that is not understood');
}

/** RSA is the name of a kind of key and stays as it is; the rules are the program's own. */
export function refusedUnfitKey(): said.Message {
    return new said.Message('openid.refused.unfit_key', 'the key the token names is not one for its algorithm, or is shorter than the RSA keys the rules take');
}

/** The token says who made it. */
export function refusedWrongIssuer(): said.Message {
    return new said.Message('openid.refused.wrong_issuer', 'the token was issued by someone else');
}

/** The token says who it was made for. */
export function refusedWrongAudience(): said.Message {
    return new said.Message('openid.refused.wrong_audience', 'the token was issued for someone else');
}

/** The token belongs to one attempt to sign in. */
export function refusedWrongNonce(): said.Message {
    return new said.Message('openid.refused.wrong_nonce', 'the token was issued for another sign-in');
}

/** The program asks for a recent sign-in. */
export function refusedStaleSignIn(): said.Message {
    return new said.Message('openid.refused.stale_sign_in', 'the token says the user signed in longer ago than is accepted');
}

/** A claim is a thing the token says, by its name in the token, such as sub. */
export function refusedWrongClaim(what: string): said.Message {
    return new said.Message('openid.refused.wrong_claim', `the token carries no accepted value of the claim ${what}`, [
        said.publicly('what', said.text(what)),
    ]);
}

/** Its time is too long ago. */
export function timingExpired(): said.Message {
    return new said.Message('openid.timing.expired', 'has expired');
}

/** It holds from a later time. */
export function timingNotYet(): said.Message {
    return new said.Message('openid.timing.not_yet', 'is not valid yet');
}

/** Its time is later than that of the machine that read it. */
export function timingIssuedAhead(): said.Message {
    return new said.Message('openid.timing.issued_ahead', 'was issued ahead of this clock');
}

/** Its two times are in the wrong order. */
export function timingBackward(): said.Message {
    return new said.Message('openid.timing.backward', 'expires before it was issued');
}

/** The time from its issue to its end is too long. */
export function timingTooLong(): said.Message {
    return new said.Message('openid.timing.too_long', 'is valid for longer than is accepted');
}

/** The time it ends is missing. */
export function timingNoExpiry(): said.Message {
    return new said.Message('openid.timing.no_expiry', 'says no time it expires');
}

/** The time it was made is missing. */
export function timingNoIssue(): said.Message {
    return new said.Message('openid.timing.no_issue', 'says no time it was issued');
}

/** Times are written as a count of seconds since the start of 1970. */
export function timingNotWhole(): said.Message {
    return new said.Message('openid.timing.not_whole', 'says a time that is not a whole number of seconds from 1970');
}
