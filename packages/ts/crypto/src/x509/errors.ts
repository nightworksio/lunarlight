// Why a certificate is not read, and why a chain of them does not vouch for its key, as the Rust
// crate names each.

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

const X509_SAYS: Readonly<Record<X509Reason, string>> = {
    too_large: 'the certificate is larger than a certificate is read from',
    malformed: 'the bytes are not one X.509 certificate in DER',
    unreadable_key: "the certificate's key is not one that is read here",
    negative_serial: "the certificate's serial number is negative, which a strict reading refuses",
    null_parameters:
        'the certificate names ECDSA with a NULL parameter, which a strict reading refuses',
    unreadable_name: "one of the certificate's alternative names is not written as its kind is",
    unreadable_constraints:
        "the certificate's name constraints are not written as RFC 5280 writes them",
    unreadable_list: 'the bytes are not one certificate revocation list in DER that is read here',
};

/**
 * Why a certificate is not read: `too_large` past `MOST_CERTIFICATE_BYTES` or `MOST_PARTS`;
 * `unreadable_key` where its key is not one that is read here; `malformed` where it is not one
 * certificate as the module says; read strictly, `negative_serial` and `null_parameters`; and,
 * asked for its names or its name constraints, `unreadable_name` where one of the names is not
 * written as its kind is, and `unreadable_constraints` where the constraints are not written as RFC
 * 5280 writes them. A revocation list that is not read is `unreadable_list`.
 */
export class X509Error extends Error {
    override readonly name = 'X509Error';
    /** Why, by the name a vector expects. */
    readonly kind: X509Reason;

    constructor(kind: X509Reason) {
        super(X509_SAYS[kind]);
        this.kind = kind;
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
    | 'unreadable_constraints'
    | 'uncompared_name'
    | 'outside_constraints'
    | 'revoked'
    | 'revocation_unknown';

const CHAIN_SAYS: Readonly<Record<ChainReason, string>> = {
    empty: 'the chain holds no certificate',
    too_long: 'the chain holds more certificates than a chain is read with',
    critical_extension:
        'a certificate of the chain marks critical an extension that is not understood',
    out_of_date: 'a certificate of the chain does not hold at this moment',
    unlinked: 'a certificate of the chain is not issued by the next one',
    not_an_authority:
        'a certificate of the chain signed another without being an authority that may',
    path_too_long: 'an authority of the chain signed below more authorities than it allows',
    unaccepted_algorithm:
        'a certificate of the chain is signed under an algorithm that is not accepted',
    unsigned: 'a certificate of the chain is not signed by its issuer',
    no_root: 'the chain does not end in a certificate one of the roots signed',
    unreadable_constraints:
        'the name constraints of an authority of the chain are not ones that are read here',
    uncompared_name:
        "a certificate of the chain bears a name that cannot be held to its authority's name constraints",
    outside_constraints: 'a certificate of the chain bears a name its authority may not vouch for',
    revoked: 'a certificate of the chain is one its issuer has taken back',
    revocation_unknown: 'no revocation list answers for a certificate of the chain at this moment',
};

/** Why a chain does not vouch for its key, by the first rule it breaks. */
export class ChainError extends Error {
    override readonly name = 'ChainError';
    /** Why, by the name a vector expects. */
    readonly kind: ChainReason;

    constructor(kind: ChainReason) {
        super(CHAIN_SAYS[kind]);
        this.kind = kind;
    }
}
