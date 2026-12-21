import { RefusedAt } from '../../bytes/src/index.ts';
import { type Secret, SecretText } from '../../secret/src/index.ts';
/** What makes a text no credential a header carries as it is, by its name in every language. */
export type CredentialKind = 'empty' | 'character';
/** Why a text is no credential a header carries, and the byte it is at; never the credential. */
export declare class CredentialError extends RefusedAt<CredentialKind> {
    readonly name = "CredentialError";
    /** @internal */
    constructor(kind: CredentialKind, at: number);
}
/**
 * A credential that a header carries as it is written: printable ASCII and spaces, with no space at
 * either end, the one rule an {@link IdempotencyKey} is held to as well. A control character would
 * end the header early and start another, a byte past ASCII is read differently by each stack, and
 * a space at an end is trimmed by some and kept by others. It is held as a secret, so its string,
 * its JSON and what Node's inspector prints are its redaction. A credential of HTTP Basic is
 * encoded before it is written, and `Authorization.basicHeader` checks it by a rule of its own.
 */
export declare class Credential {
    #private;
    /**
     * What a component's own error says where a credential it was given is no `Credential`. Each
     * component names such a refusal by a kind of its own, and every one of them says it in this one
     * sentence, which names nothing of the credential, as the Rust crate's `Credential::REFUSED`.
     */
    static readonly REFUSED = "the credential is empty, or holds a character its header cannot carry as it is written";
    /**
     * What happened, what it means and what to do, where a credential is no `Credential`: the
     * problem a component's own kind of that refusal explains itself with, so that each says it
     * alike, as the Rust crate's `Credential::EXPLAINED`.
     */
    static readonly EXPLAINED: readonly [string, string, string];
    private constructor();
    /**
     * `credential`, checked, keeping its name: a {@link CredentialError} where it is empty or holds
     * a byte a header cannot carry as it is, naming the byte it is at.
     */
    static of(credential: Secret): Credential;
    /**
     * Why `text` is no credential a header carries as it is, or nothing where it is one: what
     * {@link Credential.of} throws, for a caller that asks only whether a text would do, as
     * `unwritable` answers for a header.
     */
    static refusal(text: string): CredentialError | undefined;
    /** The header value that is the credential alone, such as an API key's. */
    value(): SecretText;
    /** The header value of the credential under `scheme`, such as `Bearer`, and a space. */
    under(scheme: string): SecretText;
    /** The credential, for the caller that sends it otherwise than in a header. */
    secret(): Secret;
    /** The redaction, by the credential's name where it has one. */
    redacted(): string;
    /** The redaction. */
    toString(): string;
    /** The redaction. */
    toJSON(): string;
}
