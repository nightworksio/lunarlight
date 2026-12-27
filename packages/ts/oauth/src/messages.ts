// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * A value is one the program was given, such as a client id.
 *
 * `oauth.reason.bad_setting`
 */
export function reasonBadSetting(): said.Message {
    return new said.Message('oauth.reason.bad_setting', 'a value given for it cannot be sent as it is');
}

/**
 * A credential is a password, a token or a key.
 *
 * `oauth.reason.bad_url`
 */
export function reasonBadUrl(): said.Message {
    return new said.Message('oauth.reason.bad_url', 'a URL is not one a credential may be sent to');
}

/**
 * The service is the one that gives out the tokens.
 *
 * `oauth.reason.refused`
 */
export function reasonRefused(): said.Message {
    return new said.Message('oauth.reason.refused', 'the service refused');
}

/**
 * The service is the one that gives out the tokens.
 *
 * `oauth.reason.busy`
 */
export function reasonBusy(): said.Message {
    return new said.Message('oauth.reason.busy', 'the service asked to be asked again later');
}

/**
 * The answer is that of the service that was asked.
 *
 * `oauth.reason.too_large`
 */
export function reasonTooLarge(): said.Message {
    return new said.Message('oauth.reason.too_large', 'the answer is longer than is read');
}

/**
 * The specification is the standard the answer is held to.
 *
 * `oauth.reason.malformed`
 */
export function reasonMalformed(): said.Message {
    return new said.Message('oauth.reason.malformed', 'the answer is not written as its specification writes it');
}

/**
 * A code is one a person types on another device to sign in there.
 *
 * `oauth.reason.tokenless`
 */
export function reasonTokenless(): said.Message {
    return new said.Message('oauth.reason.tokenless', 'the answer holds no token or code that can be sent');
}

/**
 * The issuer is the service that gives out the tokens.
 *
 * `oauth.reason.wrong_issuer`
 */
export function reasonWrongIssuer(): said.Message {
    return new said.Message('oauth.reason.wrong_issuer', 'the answer names another issuer than the one asked');
}

/**
 * The metadata is a document in which an API describes itself.
 *
 * `oauth.reason.wrong_resource`
 */
export function reasonWrongResource(): said.Message {
    return new said.Message('oauth.reason.wrong_resource', 'the metadata names another API than the one it was asked for');
}

/**
 * The state is a text the browser is sent with, and has to come back with.
 *
 * `oauth.reason.wrong_state`
 */
export function reasonWrongState(): said.Message {
    return new said.Message('oauth.reason.wrong_state', 'the browser came back with another state than it was sent with');
}

/**
 * An assertion is a signed text by which a program shows who it is.
 *
 * `oauth.reason.unsigned`
 */
export function reasonUnsigned(): said.Message {
    return new said.Message('oauth.reason.unsigned', 'the assertion could not be signed');
}

/**
 * A request holds random bytes, so that nobody can guess it.
 *
 * `oauth.reason.unrandom`
 */
export function reasonUnrandom(): said.Message {
    return new said.Message('oauth.reason.unrandom', 'no random bytes could be drawn');
}

/**
 * The request was for the keys of a provider, or about a token.
 *
 * `oauth.reason.unanswered`
 */
export function reasonUnanswered(): said.Message {
    return new said.Message('oauth.reason.unanswered', 'nothing answered the request');
}

/**
 * The provider is the service people sign in at. A token names the key it was signed with.
 *
 * `oauth.reason.unknown_key`
 */
export function reasonUnknownKey(): said.Message {
    return new said.Message('oauth.reason.unknown_key', 'the provider publishes no key the token names');
}

/**
 * The provider is the service people sign in at.
 *
 * `oauth.reason.unfit_key`
 */
export function reasonUnfitKey(): said.Message {
    return new said.Message('oauth.reason.unfit_key', 'the provider publishes no key that fits how the token is signed');
}

/**
 * It follows one of the messages under `reason`, or that with another part after it. The answer was longer than this many bytes.
 *
 * `oauth.part.limit`
 */
export function partLimit(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (said.one(most)) {
        return new said.Message('oauth.part.limit', `${what.english}, which is ${most} byte`, given);
    }
    return new said.Message('oauth.part.limit', `${what.english}, which is ${most} bytes`, given);
}

/**
 * It follows one of the messages under `reason`, or that with another part after it. The code is the word the service named its refusal by.
 *
 * `oauth.part.code`
 */
export function partCode(what: said.Message, code: string): said.Message {
    return new said.Message('oauth.part.code', `${what.english}: ${code}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('code', said.text(code)),
    ]);
}

/**
 * It follows one of the messages under `reason`, or that with another part after it. The code and the number are those the service named its refusal by.
 *
 * `oauth.part.code_and_number`
 */
export function partCodeAndNumber(what: said.Message, code: string, number: number | bigint): said.Message {
    return new said.Message('oauth.part.code_and_number', `${what.english}: ${code} (${number})`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('code', said.text(code)),
        said.publicly('number', said.whole(number)),
    ]);
}

/**
 * It follows one of the messages under `reason`, or that with another part after it. The number is the one the service named its refusal by.
 *
 * `oauth.part.number`
 */
export function partNumber(what: said.Message, number: number | bigint): said.Message {
    return new said.Message('oauth.part.number', `${what.english}: ${number}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('number', said.whole(number)),
    ]);
}

/**
 * It follows one of the messages under `reason`, or that with another part after it. The status is the number of an HTTP answer, such as 400.
 *
 * `oauth.part.status`
 */
export function partStatus(what: said.Message, status: number | bigint): said.Message {
    return new said.Message('oauth.part.status', `${what.english}, status ${status}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('status', said.whole(status)),
    ]);
}

/**
 * It follows one of the messages under `reason`, or that with another part after it. The s stands for seconds.
 *
 * `oauth.part.wait`
 */
export function partWait(what: said.Message, seconds: number | bigint): said.Message {
    return new said.Message('oauth.part.wait', `${what.english}, for ${seconds}s`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('seconds', said.whole(seconds)),
    ]);
}

/**
 * It follows one of the messages under `reason`, or that with another part after it. The endpoint is the name of a URL in the metadata of a service, such as `jwks_uri`.
 *
 * `oauth.part.endpoint`
 */
export function partEndpoint(what: said.Message, endpoint: string): said.Message {
    return new said.Message('oauth.part.endpoint', `${what.english}, ${endpoint}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('endpoint', said.text(endpoint)),
    ]);
}

/**
 * It follows one of the messages under `reason`, or that with another part after it. The fault is the name of what is wrong with the URL, such as plain.
 *
 * `oauth.named.fault`
 */
export function namedFault(what: said.Message, fault: string): said.Message {
    return new said.Message('oauth.named.fault', `${what.english}: ${fault}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('fault', said.text(fault)),
    ]);
}

/**
 * The access token is a text a program sends to show that it may use an API.
 *
 * `oauth.refused.malformed`
 */
export function refusedMalformed(): said.Message {
    return new said.Message('oauth.refused.malformed', 'the access token is not written as its specification writes it');
}

/**
 * Another kind of token was sent, such as one that says who a person is.
 *
 * `oauth.refused.wrong_type`
 */
export function refusedWrongType(): said.Message {
    return new said.Message('oauth.refused.wrong_type', 'the token does not say it is an access token');
}

/**
 * An algorithm is a way to sign.
 *
 * `oauth.refused.wrong_algorithm`
 */
export function refusedWrongAlgorithm(): said.Message {
    return new said.Message('oauth.refused.wrong_algorithm', 'the access token is signed with an algorithm that is not accepted');
}

/**
 * The issuer is the service that gave the token out.
 *
 * `oauth.refused.wrong_issuer`
 */
export function refusedWrongIssuer(): said.Message {
    return new said.Message('oauth.refused.wrong_issuer', 'the access token is of no issuer that is accepted');
}

/**
 * Whoever sends such a token has to prove that a key is theirs.
 *
 * `oauth.refused.bound`
 */
export function refusedBound(): said.Message {
    return new said.Message('oauth.refused.bound', 'the access token is bound to a key, whose proof is not checked');
}

/**
 * The access token is a text a program sends to show that it may use an API.
 *
 * `oauth.refused.wrong_audience`
 */
export function refusedWrongAudience(): said.Message {
    return new said.Message('oauth.refused.wrong_audience', 'the access token is not meant for this API');
}

/**
 * The access token is a text a program sends to show that it may use an API.
 *
 * `oauth.refused.expired`
 */
export function refusedExpired(): said.Message {
    return new said.Message('oauth.refused.expired', 'the access token has expired');
}

/**
 * A token can name the time from which it is good.
 *
 * `oauth.refused.not_yet_valid`
 */
export function refusedNotYetValid(): said.Message {
    return new said.Message('oauth.refused.not_yet_valid', 'the access token is not valid yet');
}

/**
 * A token names the key it was signed with.
 *
 * `oauth.refused.unknown_key`
 */
export function refusedUnknownKey(): said.Message {
    return new said.Message('oauth.refused.unknown_key', 'the access token names a key its issuer does not publish');
}

/**
 * A token names the key it was signed with.
 *
 * `oauth.refused.unfit_key`
 */
export function refusedUnfitKey(): said.Message {
    return new said.Message('oauth.refused.unfit_key', 'the key the access token names does not fit how it is signed');
}

/**
 * A key checks the signature a token carries.
 *
 * `oauth.refused.wrong_signature`
 */
export function refusedWrongSignature(): said.Message {
    return new said.Message('oauth.refused.wrong_signature', "the access token's signature is not its key's");
}

/**
 * The issuer was asked about the token.
 *
 * `oauth.refused.inactive`
 */
export function refusedInactive(): said.Message {
    return new said.Message('oauth.refused.inactive', "the access token's issuer says it is not active");
}

/**
 * A scope is a part of an API a token is good for.
 *
 * `oauth.refused.insufficient_scope`
 */
export function refusedInsufficientScope(): said.Message {
    return new said.Message('oauth.refused.insufficient_scope', 'the access token lacks a scope that is asked for');
}

/**
 * The reason is one of the messages under `reason`, with the parts after it.
 *
 * `oauth.refused.unchecked`
 */
export function refusedUnchecked(reason: said.Message): said.Message {
    return new said.Message('oauth.refused.unchecked', `the access token could not be checked: ${reason.english}`, [
        said.publicly('reason', said.nested(reason.said)),
    ]);
}
