// Why a relying party was not built, a ceremony not begun, or what an authenticator handed back
// refused, by the same kinds as in Rust.

import { CryptoError, KeyError, x509 } from '@nightworksio/lunarlight-crypto';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import {
    type Message,
    type Said,
    type Says,
    type Sentence,
    messageOf,
} from '@nightworksio/lunarlight-said';

import * as explained from './explained.ts';
import * as messages from './messages.ts';

/** What each kind says, in the order a ceremony is checked in. */
const SAID = {
    configuration: (): Message => messages.kindConfiguration(),
    rp_id: (): Message => messages.kindRpId(),
    app_id: (): Message => messages.kindAppId(),
    android_apps: (): Message => messages.kindAndroidApps(),
    origins: (): Message => messages.kindOrigins(),
    top_origins: (): Message => messages.kindTopOrigins(),
    algorithms: (): Message => messages.kindAlgorithms(),
    formats: (): Message => messages.kindFormats(),
    roots: (): Message => messages.kindRoots(),
    status_list: (): Message => messages.kindStatusList(),
    models: (): Message => messages.kindModels(),
    lifetime: (): Message => messages.kindLifetime(),
    user: (): Message => messages.kindUser(),
    listed: (): Message => messages.kindListed(),
    random: (): Message => messages.kindRandom(),
    record: (): Message => messages.kindRecord(),
    app_key: (): Message => messages.kindAppKey(),
    response: (): Message => messages.kindResponse(),
    ceremony: (): Message => messages.kindCeremony(),
    expired: (): Message => messages.kindExpired(),
    not_allowed: (): Message => messages.kindNotAllowed(),
    user_handle: (): Message => messages.kindUserHandle(),
    client_data: (): Message => messages.kindClientData(),
    type: (): Message => messages.kindType(),
    challenge: (): Message => messages.kindChallenge(),
    origin: (): Message => messages.kindOrigin(),
    cross_origin: (): Message => messages.kindCrossOrigin(),
    top_origin: (): Message => messages.kindTopOrigin(),
    attestation_object: (): Message => messages.kindAttestationObject(),
    assertion: (): Message => messages.kindAssertion(),
    authenticator_data: (): Message => messages.kindAuthenticatorData(),
    rp_id_hash: (): Message => messages.kindRpIdHash(),
    user_present: (): Message => messages.kindUserPresent(),
    user_verified: (): Message => messages.kindUserVerified(),
    backup_state: (): Message => messages.kindBackupState(),
    backup_eligible: (): Message => messages.kindBackupEligible(),
    id: (): Message => messages.kindId(),
    algorithm: (): Message => messages.kindAlgorithm(),
    public_key: (): Message => messages.kindPublicKey(),
    unsupported_format: (): Message => messages.kindUnsupportedFormat(),
    format_not_allowed: (): Message => messages.kindFormatNotAllowed(),
    attestation_statement: (): Message => messages.kindAttestationStatement(),
    certificate: (): Message => messages.kindCertificate(),
    attestation_certificate: (): Message => messages.kindAttestationCertificate(),
    aaguid: (): Message => messages.kindAaguid(),
    environment: (): Message => messages.kindEnvironment(),
    attestation_algorithm: (): Message => messages.kindAttestationAlgorithm(),
    pub_area: (): Message => messages.kindPubArea(),
    attested_key: (): Message => messages.kindAttestedKey(),
    key_id: (): Message => messages.kindKeyId(),
    cert_info: (): Message => messages.kindCertInfo(),
    nonce: (): Message => messages.kindNonce(),
    key_description: (): Message => messages.kindKeyDescription(),
    software: (): Message => messages.kindSoftware(),
    security_level: (): Message => messages.kindSecurityLevel(),
    root_of_trust: (): Message => messages.kindRootOfTrust(),
    android_app: (): Message => messages.kindAndroidApp(),
    attestation_signature: (): Message => messages.kindAttestationSignature(),
    revoked: (): Message => messages.kindRevoked(),
    models_expired: (): Message => messages.kindModelsExpired(),
    model: (): Message => messages.kindModel(),
    model_status: (): Message => messages.kindModelStatus(),
    chain: (): Message => messages.kindChain(),
    no_root: (): Message => messages.kindNoRoot(),
    signature: (): Message => messages.kindSignature(),
    counter: (): Message => messages.kindCounter(),
    unverifiable: (): Message => messages.kindUnverifiable(),
} as const;

/** What went wrong, by the name it has in every language. */
export type Kind = keyof typeof SAID;

/** Every kind, in the order a ceremony is checked in, as Rust declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** What `kind` means, as the crate says it. */
export function says(kind: Kind): string {
    return SAID[kind]().english;
}

/** What happened, what it means and what to do. */
type Explained = readonly [what: Sentence, means: Sentence, todo: Sentence];

/** What happened, what it means and what to do, for each kind that is not a refusal probed. */
const EXPLAINED: Readonly<Partial<Record<Kind, () => Explained>>> = {
    configuration: () => [
        explained.explainedConfigurationWhat(),
        explained.explainedUnbuilt(),
        explained.explainedConfigurationTodo(),
    ],
    rp_id: () => [
        explained.explainedRpIdWhat(),
        explained.explainedUnbuilt(),
        explained.explainedRpIdTodo(),
    ],
    app_id: () => [
        explained.explainedAppIdWhat(),
        explained.explainedUnbuilt(),
        explained.explainedAppIdTodo(),
    ],
    android_apps: () => [
        explained.explainedAndroidAppsWhat(),
        explained.explainedUnbuilt(),
        explained.explainedAndroidAppsTodo(),
    ],
    origins: () => [
        explained.explainedOriginsWhat(),
        explained.explainedUnbuilt(),
        explained.explainedOriginsTodo(),
    ],
    top_origins: () => [
        explained.explainedTopOriginsWhat(),
        explained.explainedUnbuilt(),
        explained.explainedTopOriginsTodo(),
    ],
    algorithms: () => [
        explained.explainedAlgorithmsWhat(),
        explained.explainedUnbuilt(),
        explained.explainedAlgorithmsTodo(),
    ],
    formats: () => [
        explained.explainedFormatsWhat(),
        explained.explainedUnbuilt(),
        explained.explainedFormatsTodo(),
    ],
    roots: () => [
        explained.explainedRootsWhat(),
        explained.explainedUnbuilt(),
        explained.explainedRootsTodo(),
    ],
    status_list: () => [
        explained.explainedStatusListWhat(),
        explained.explainedUnbuilt(),
        explained.explainedStatusListTodo(),
    ],
    models: () => [
        explained.explainedModelsWhat(),
        explained.explainedUnbuilt(),
        explained.explainedModelsTodo(),
    ],
    lifetime: () => [
        explained.explainedLifetimeWhat(),
        explained.explainedUnbuilt(),
        explained.explainedLifetimeTodo(),
    ],
    user: () => [
        explained.explainedUserWhat(),
        explained.explainedUnbegun(),
        explained.explainedUserTodo(),
    ],
    listed: () => [
        explained.explainedListedWhat(),
        explained.explainedUnbegun(),
        explained.explainedListedTodo(),
    ],
    random: () => [
        explained.explainedRandomWhat(),
        explained.explainedUnbegun(),
        explained.explainedRandomTodo(),
    ],
    record: () => [
        explained.explainedRecordWhat(),
        explained.explainedUnread(),
        explained.explainedRecordTodo(),
    ],
    app_key: () => [
        explained.explainedAppKeyWhat(),
        explained.explainedUnread(),
        explained.explainedAppKeyTodo(),
    ],
    ceremony: () => [
        explained.explainedCeremonyWhat(),
        explained.explainedUnread(),
        explained.explainedCeremonyTodo(),
    ],
    response: () => [
        explained.explainedResponseWhat(),
        explained.explainedRefused(),
        explained.explainedResponseTodo(),
    ],
    expired: () => [
        explained.explainedExpiredWhat(),
        explained.explainedRefused(),
        explained.explainedExpiredTodo(),
    ],
    models_expired: () => [
        explained.explainedModelsExpiredWhat(),
        explained.explainedRefused(),
        explained.explainedModelsExpiredTodo(),
    ],
    unverifiable: () => [
        explained.explainedUnverifiableWhat(),
        explained.explainedRefused(),
        explained.explainedUnverifiableTodo(),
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
export class WebAuthnError extends Error implements Explain, Says {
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

    /** What it says in no language, the refusal it passes on private in it. */
    readonly said: Said;
    readonly #message: Message;

    /** @internal */
    constructor(kind: Kind, cause?: Cause) {
        const what = SAID[kind]();
        const message = cause === undefined ? what : messages.because(what, messageOf(cause));
        super(message.english, { cause });
        this.said = message.said;
        this.#message = message;
        this.kind = kind;
        this.key = cause instanceof KeyError ? cause : undefined;
        this.crypto = cause instanceof CryptoError ? cause : undefined;
        this.certificate = cause instanceof x509.X509Error ? cause : undefined;
        this.chain = cause instanceof x509.ChainError ? cause : undefined;
    }

    explain(code: Code): Problem {
        const [what, means, todo] = EXPLAINED[this.kind]?.() ?? [
            explained.explainedProbedWhat(),
            explained.explainedRefused(),
            explained.explainedProbedTodo(),
        ];
        return Problem.saying(code, what, means, todo).withDetail(this.#message);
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
