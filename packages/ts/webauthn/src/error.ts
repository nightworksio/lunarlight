// Why a relying party was not built, a ceremony not begun, or what an authenticator handed back
// refused, by the same kinds as in Rust.

import { CryptoError, KeyError, x509 } from '@nightworksio/lunarlight-crypto';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';

/** What each kind means, word for word what the crate says, in the order a ceremony is checked in. */
const SAYS = {
    configuration:
        'the configuration is not a JSON object of the names a configuration has, each of its type',
    rp_id: "the relying party's id is not a domain written in lower case",
    app_id: 'the App IDs are none, or one is not a Team ID, a dot and a bundle ID, or is given twice',
    android_apps:
        "the Android apps are none, or one is not a package name with its signing certificates' SHA-256, or is given twice",
    origins:
        "the origins are none, or one is not an https origin, http on localhost or an Android app's, or is given twice",
    top_origins: 'a top origin is not an https origin or http on localhost, or is given twice',
    algorithms:
        'the algorithms are none, or one is given twice or is not one a passkey signs with here',
    formats:
        'the formats are none but compound, or one is given twice or is not an attestation format read here',
    roots: 'a root is not a certificate or is given twice, is given for a format not allowed or with no chain, or a format of chains alone has none',
    status_list:
        'the status list is not an object of entries named by serial numbers, or is given where android-key is not allowed',
    models: 'the models are not a list as one is kept, are none, or are given beside roots, the format none or unrooted chains',
    lifetime: 'a challenge stands for 30 seconds at the least and 10 minutes at most',
    user: "a name is empty or longer than 1024 bytes, or the user's handle is not 1 to 64 bytes",
    listed: 'more than 64 passkeys are listed',
    random: 'the host gave no random bytes for the challenge',
    record: "the passkey's stored record cannot be read",
    app_key: "the app's stored key cannot be read",
    response: "the response is not the JSON of a passkey's response to this ceremony",
    ceremony: 'the pending ceremony cannot be read, or is of the other ceremony',
    expired:
        'the challenge was issued longer ago than it stands for, or ahead of the time it is checked at',
    not_allowed: 'the passkey is not one this ceremony allowed',
    user_handle: "the user handle is missing, or is not the passkey's user's",
    client_data: 'the client data is not a JSON object with each member of its type',
    type: 'the client data is of another ceremony',
    challenge: "the client data's challenge is not the ceremony's",
    origin: 'the page or the app is not one of the configured origins',
    cross_origin: 'the ceremony ran in a frame of another origin',
    top_origin: 'the page the frame ran in is not one of the configured top origins',
    attestation_object:
        'the attestation object is not a CBOR map of fmt, attStmt and authData alone',
    assertion: 'the assertion is not a CBOR map of signature and authenticatorData alone',
    authenticator_data: 'the authenticator data is not written as its flags say',
    rp_id_hash: 'the authenticator data is for another relying party',
    user_present: 'the authenticator did not see the user present',
    user_verified: 'the authenticator did not verify the user',
    backup_state: 'the passkey says it is backed up and cannot be',
    backup_eligible:
        'the passkey can be backed up where that is refused, or says otherwise of it than it did',
    id: "the passkey's id is longer than 1023 bytes or not the one the response names",
    algorithm: "the passkey's algorithm is not one the relying party takes",
    public_key: "the passkey's public key cannot be read or is too short to trust",
    unsupported_format: "the attestation's format is not one read here",
    format_not_allowed: "the attestation's format is not one the relying party allows",
    attestation_statement: 'the attestation statement is not written as its format writes one',
    certificate: 'a certificate of the attestation cannot be read',
    attestation_certificate: "the attestation's certificate is not what its format requires",
    aaguid: "the attestation's certificate names another model than the authenticator data",
    environment: "the app's key is of an App Attest environment not taken",
    attestation_algorithm:
        "the attestation statement's algorithm is not the passkey's, its key's or its format's",
    pub_area: "the TPM's description of the key cannot be read",
    attested_key: "the key the attestation vouches for is not the passkey's",
    key_id: 'the key Apple certified is not the one the app named',
    cert_info: 'what the TPM signed is not of this key and this ceremony',
    nonce: 'the certificate Apple made for the passkey is of another ceremony',
    key_description:
        "the Android key's description is unreadable, of another challenge, or of a key not made as it must be",
    software: 'the Android key is kept in software',
    security_level: 'the Android key is kept below the security level taken',
    root_of_trust: "the Android key's phone is unlocked or did not boot verified",
    android_app: 'the Android key was made for no app taken',
    attestation_signature: "the attestation's signature does not hold",
    revoked: "a certificate of the Android key's chain is one Google's status list names",
    models_expired: 'the metadata the models were read from is overdue',
    model: "the authenticator's model is not one the relying party takes",
    model_status: "the authenticator's model was reported as one refused",
    chain: "the attestation's certificates are not a chain",
    no_root: "the attestation's chain reaches none of the relying party's roots",
    signature: 'the signature does not hold',
    counter: 'the signature counter did not go up, or an attested key has signed before',
    unverifiable: 'the verifier would not check the signature',
} as const;

/** What went wrong, by the name it has in every language. */
export type Kind = keyof typeof SAYS;

/** Every kind, in the order a ceremony is checked in, as Rust declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAYS) as Kind[];

/** What `kind` means, as the crate says it. */
export function says(kind: Kind): string {
    return SAYS[kind];
}

/** What a configuration that does not hold means. */
const UNBUILT = 'The relying party was not built, so no ceremony can begin.';

/** What a ceremony that could not begin means. */
const UNBEGUN = 'No ceremony was begun, and nothing was handed to the browser.';

/** What a stored value that cannot be read means. */
const UNREAD = 'Nothing was checked.';

/** What a refused ceremony means. */
const REFUSED =
    'The passkey was not taken: nothing was registered and nobody signed in. Show the person one refusal whatever the reason, and ask them to try again.';

/** What to do about a refusal an attacker could have caused as well as a mistake. */
const PROBED =
    'Log the reason; tell the person only that it did not work, since a refusal that names its reason answers whoever probes it.';

/** What happened, what it means and what to do, for each kind that is not a refusal probed. */
const EXPLAINED: Readonly<Partial<Record<Kind, readonly [string, string, string]>>> = {
    configuration: [
        'The configuration is not one a relying party is read from.',
        UNBUILT,
        'Write it as a JSON object with id, name and origins, and only the other names a configuration has.',
    ],
    rp_id: [
        "The relying party's id is not a domain.",
        UNBUILT,
        'Give the domain the passkeys are for, in lower case, with no scheme, port or path: example.org.',
    ],
    app_id: [
        'An App ID is not one App Attest names an app by.',
        UNBUILT,
        "List each App ID once, as the app's Team ID, a dot and its bundle ID: ABCDE12345.com.example.app.",
    ],
    android_apps: [
        'An Android app is not one a key attestation names an app by.',
        UNBUILT,
        'List each app once, by its package name and the SHA-256 of each certificate it is signed with, in base64url.',
    ],
    origins: [
        'An origin is one no browser writes.',
        UNBUILT,
        "List each origin once, as https://host with a port only where it is not 443, http://localhost while developing, or an Android app's android:apk-key-hash: origin.",
    ],
    top_origins: [
        'A top origin is one no browser writes.',
        UNBUILT,
        'List each page a ceremony may be framed in once, as https://host.',
    ],
    algorithms: [
        'The algorithms are not ones a passkey signs with here.',
        UNBUILT,
        'List COSE numbers once each, such as -8, -7 and -257; ES512 and Ed448 are not checked here.',
    ],
    formats: [
        'The attestation formats are not ones read here.',
        UNBUILT,
        'List each format once, such as none and packed, and compound only beside the formats its statements are in.',
    ],
    roots: [
        "The roots are not ones an attestation's chain is checked to.",
        UNBUILT,
        "Give each format's roots once each, as certificates in DER in base64, only for the formats that are allowed and never for none or compound; and give roots for every format that vouches by a chain alone, or allow chains that reach none.",
    ],
    status_list: [
        "Google's status list is not one an Android key is checked against.",
        UNBUILT,
        'Hand over the JSON Google serves at https://android.googleapis.com/attestation/status, whole, and only where android-key is allowed.',
    ],
    models: [
        'The authenticator models are not ones an attestation is held to.',
        UNBUILT,
        'Hand over the list as it was read from the metadata or kept, with a model in it; list only formats that vouch by a chain, not none, and give no roots beside it and no leave for chains that reach none, since each model has its own roots.',
    ],
    lifetime: [
        "The challenge's lifetime is out of bounds.",
        UNBUILT,
        'Have a challenge stand between 30 seconds and 10 minutes; 5 minutes is usual.',
    ],
    user: [
        "The user's handle or a name is out of bounds.",
        UNBEGUN,
        'Give a handle of 1 to 64 random bytes, never a name or an address, and names of at most 1024 bytes.',
    ],
    listed: ['Too many passkeys are named.', UNBEGUN, "Name at most 64 of the user's passkeys."],
    random: [
        'No challenge could be drawn.',
        UNBEGUN,
        'Run where the host has a source of random bytes, and try again.',
    ],
    record: [
        "A stored passkey's record cannot be read.",
        UNREAD,
        'Keep the record as the relying party wrote it, whole.',
    ],
    app_key: [
        "An app's stored key cannot be read.",
        UNREAD,
        'Keep the key as its attestation answered it, written whole, and its counter as the last assertion left it.',
    ],
    ceremony: [
        'The pending ceremony cannot be read, or is of the other ceremony.',
        UNREAD,
        'Keep the ceremony as it was begun, sealed where the person could change it, and hand it back with the answer to it.',
    ],
    response: [
        "The browser's answer is not a passkey's response.",
        REFUSED,
        'Send what PublicKeyCredential.toJSON() wrote, whole.',
    ],
    expired: ['The challenge is not good at this time.', REFUSED, 'Begin the ceremony again.'],
    models_expired: [
        'The metadata of the authenticator models is overdue.',
        REFUSED,
        'Fetch the metadata again, and build the relying party with what it lists.',
    ],
    unverifiable: [
        'The signature could not be checked.',
        REFUSED,
        'Hand over a verifier that checks every algorithm the relying party takes.',
    ],
};

/** Whose refusal a `WebAuthnError` passes on. */
type Cause = KeyError | CryptoError | x509.X509Error | x509.ChainError;

/**
 * Why a relying party was not built, a ceremony not begun, or a response refused: its kind, with
 * the key's, the verifier's, a certificate's or a chain's own refusal where one of them refused. It
 * holds nothing of what was handed over.
 *
 * The kinds are for the caller's logs: a person is shown one refusal whatever the kind, since one
 * that tells a wrong origin from a wrong challenge from a wrong signature answers whoever probes it.
 */
export class WebAuthnError extends Error implements Explain {
    override readonly name = 'WebAuthnError';
    /** What went wrong, the same in every language. */
    readonly kind: Kind;
    /** The refusal of the passkey's key, where that is why. */
    readonly key: KeyError | undefined;
    /** The refusal of the verifier, where that is why. */
    readonly crypto: CryptoError | undefined;
    /** Why a certificate of the attestation could not be read, where that is why. */
    readonly certificate: x509.X509Error | undefined;
    /**
     * The rule of a chain the attestation's certificates broke, where that is why. A chain that
     * reaches no root is `no_root`, which a relying party may allow.
     */
    readonly chain: x509.ChainError | undefined;

    /** @internal */
    constructor(kind: Kind, cause?: Cause) {
        super(cause === undefined ? SAYS[kind] : `${SAYS[kind]}: ${cause.message}`, { cause });
        this.kind = kind;
        this.key = cause instanceof KeyError ? cause : undefined;
        this.crypto = cause instanceof CryptoError ? cause : undefined;
        this.certificate = cause instanceof x509.X509Error ? cause : undefined;
        this.chain = cause instanceof x509.ChainError ? cause : undefined;
    }

    explain(code: Code): Problem {
        const [what, means, todo] = EXPLAINED[this.kind] ?? [
            "The passkey's answer did not hold.",
            REFUSED,
            PROBED,
        ];
        return new Problem(code, what, means, todo, this.message);
    }
}

/** Throws a refusal of `kind`. */
export function refuse(kind: Kind): never {
    throw new WebAuthnError(kind);
}

/**
 * What `read` answers, or a refusal of `kind` where it throws: for a reader of another package,
 * such as CBOR's, whose refusal is this package's `kind` where it reads what a browser handed over.
 */
export function readOr<T>(kind: Kind, read: () => T): T {
    try {
        return read();
    } catch {
        return refuse(kind);
    }
}
