// Why a certificate is not read, and why a chain of them does not vouch for its key, as the Rust
// crate names each.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from '../messages.ts';

/** Why a certificate is not read, by its name in every language. */
export type X509Reason =
    | 'too_large'
    | 'malformed'
    | 'unreadable_key'
    | 'negative_serial'
    | 'null_parameters'
    | 'unreadable_name'
    | 'unreadable_constraints'
    | 'unreadable_list';

/** What each reason means. */
const X509_SAID: Readonly<Record<X509Reason, () => Message>> = {
    too_large: () => messages.certificateTooLarge(),
    malformed: () => messages.certificateMalformed(),
    unreadable_key: () => messages.certificateUnreadableKey(),
    negative_serial: () => messages.certificateNegativeSerial(),
    null_parameters: () => messages.certificateNullParameters(),
    unreadable_name: () => messages.certificateUnreadableName(),
    unreadable_constraints: () => messages.certificateUnreadableConstraints(),
    unreadable_list: () => messages.certificateUnreadableList(),
};

/**
 * Why a certificate is not read: `too_large` past `MOST_CERTIFICATE_BYTES` or `MOST_PARTS`;
 * `unreadable_key` where its key is not one that is read here; `malformed` where it is not one
 * certificate as the module says; read strictly, `negative_serial` and `null_parameters`; and,
 * asked for its names or its name constraints, `unreadable_name` where one of the names is not
 * written as its kind is, and `unreadable_constraints` where the constraints are not written as RFC
 * 5280 writes them. A revocation list that is not read is `unreadable_list`.
 */
export class X509Error extends Error implements Says {
    override readonly name = 'X509Error';
    /** Why, by the name a vector expects. */
    readonly kind: X509Reason;
    /** What it says, in no language. */
    readonly said: Said;

    constructor(kind: X509Reason) {
        const message = X509_SAID[kind]();
        super(message.english);
        this.kind = kind;
        this.said = message.said;
    }
}

/** Why a chain does not vouch for its key, by its name in every language. */
export type ChainReason =
    | 'empty'
    | 'too_long'
    | 'critical_extension'
    | 'out_of_date'
    | 'unlinked'
    | 'not_an_authority'
    | 'path_too_long'
    | 'unaccepted_algorithm'
    | 'unsigned'
    | 'no_root'
    | 'root_out_of_date'
    | 'unreadable_constraints'
    | 'uncompared_name'
    | 'outside_constraints'
    | 'revoked'
    | 'revocation_unknown';

/** What each rule a chain breaks means. */
const CHAIN_SAID: Readonly<Record<ChainReason, () => Message>> = {
    empty: () => messages.chainEmpty(),
    too_long: () => messages.chainTooLong(),
    critical_extension: () => messages.chainCriticalExtension(),
    out_of_date: () => messages.chainOutOfDate(),
    unlinked: () => messages.chainUnlinked(),
    not_an_authority: () => messages.chainNotAnAuthority(),
    path_too_long: () => messages.chainPathTooLong(),
    unaccepted_algorithm: () => messages.chainUnacceptedAlgorithm(),
    unsigned: () => messages.chainUnsigned(),
    no_root: () => messages.chainNoRoot(),
    root_out_of_date: () => messages.chainRootOutOfDate(),
    unreadable_constraints: () => messages.chainUnreadableConstraints(),
    uncompared_name: () => messages.chainUncomparedName(),
    outside_constraints: () => messages.chainOutsideConstraints(),
    revoked: () => messages.chainRevoked(),
    revocation_unknown: () => messages.chainRevocationUnknown(),
};

/** Why a chain does not vouch for its key, by the first rule it breaks. */
export class ChainError extends Error implements Says {
    override readonly name = 'ChainError';
    /** Why, by the name a vector expects. */
    readonly kind: ChainReason;
    /** What it says, in no language. */
    readonly said: Said;

    constructor(kind: ChainReason) {
        const message = CHAIN_SAID[kind]();
        super(message.english);
        this.kind = kind;
        this.said = message.said;
    }
}
