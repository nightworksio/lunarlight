// A credential written into a header as it is, a bearer token, an API key or a server's token,
// checked once when it is given, as the Rust crate's `Credential` is. A credential that ends in the
// line end its file ended in, or holds a space it was pasted with, would be refused by one client,
// cut short by another and trimmed by a third; one checked here is sent the same way by each.

import { RefusedAt } from '@nightworksio/lunarlight-shared';
import type { Message, Sentence } from '@nightworksio/lunarlight-said';
import { type Secret, SecretText, inspectedAsRedacted } from '@nightworksio/lunarlight-secret';

import { unwrittenAt } from './field.ts';
import {
    credentialRefused,
    explainedCredentialMeans,
    explainedCredentialTodo,
    explainedCredentialWhat,
} from './messages.ts';

/** What makes a text no credential a header carries as it is, by its name in every language. */
export type CredentialKind = 'empty' | 'character';

const SAYS: Readonly<Record<CredentialKind, string>> = {
    empty: 'a credential is not empty',
    character: 'a credential is printable ASCII and spaces, with no space at an end',
};

/** Why a text is no credential a header carries, and the byte it is at; never the credential. */
export class CredentialError extends RefusedAt<CredentialKind> {
    override readonly name = 'CredentialError';

    /** @internal */
    constructor(kind: CredentialKind, at: number) {
        super(kind, SAYS[kind], at);
    }
}

/**
 * A credential that a header carries as it is written: printable ASCII and spaces, with no space at
 * either end, the one rule an {@link IdempotencyKey} is held to as well. A control character would
 * end the header early and start another, a byte past ASCII is read differently by each stack, and
 * a space at an end is trimmed by some and kept by others. It is held as a secret, so its string,
 * its JSON and what Node's inspector prints are its redaction. A credential of HTTP Basic is
 * encoded before it is written, and `Authorization.basicHeader` checks it by a rule of its own.
 */
export class Credential {
    /**
     * What a component's own error says where a credential it was given is no `Credential`. Each
     * component names such a refusal by a kind of its own, and every one of them says it in this one
     * sentence, which names nothing of the credential, as the Rust crate's `Credential::REFUSED`.
     */
    static readonly REFUSED =
        'the credential is empty, or holds a character its header cannot carry as it is written';

    /**
     * What happened, what it means and what to do, where a credential is no `Credential`: the
     * problem a component's own kind of that refusal explains itself with, so that each says it
     * alike, as the Rust crate's `Credential::EXPLAINED`.
     */
    static readonly EXPLAINED: readonly [string, string, string] = [
        'A credential could not be carried in a header as it is.',
        'No request carries it, so it is sent nowhere.',
        'Give it as it was issued, of printable ASCII and spaces with no space or line end at either end, as the detail says.',
    ];

    /** {@link REFUSED} as a message, for a component whose own error is one. */
    static refused(): Message {
        return credentialRefused();
    }

    /** {@link EXPLAINED} as messages: what happened, what it means and what to do. */
    static explained(): readonly [Sentence, Sentence, Sentence] {
        return [explainedCredentialWhat(), explainedCredentialMeans(), explainedCredentialTodo()];
    }

    readonly #secret: Secret;

    private constructor(secret: Secret) {
        this.#secret = secret;
    }

    /**
     * `credential`, checked, keeping its name: a {@link CredentialError} where it is empty or holds
     * a byte a header cannot carry as it is, naming the byte it is at.
     */
    static of(credential: Secret): Credential {
        const refused = Credential.refusal(credential.expose());
        if (refused !== undefined) {
            throw refused;
        }
        return new Credential(credential);
    }

    /**
     * Why `text` is no credential a header carries as it is, or nothing where it is one: what
     * {@link Credential.of} throws, for a caller that asks only whether a text would do, as
     * `unwritable` answers for a header.
     */
    static refusal(text: string): CredentialError | undefined {
        if (text === '') {
            return new CredentialError('empty', 0);
        }
        const at = unwrittenAt(text);
        return at === undefined ? undefined : new CredentialError('character', at);
    }

    /** The header value that is the credential alone, such as an API key's. */
    value(): SecretText {
        return SecretText.of(this.#secret);
    }

    /** The header value of the credential under `scheme`, such as `Bearer`, and a space. */
    under(scheme: string): SecretText {
        return SecretText.of(`${scheme} `).andSecret(this.#secret);
    }

    /** The credential, for the caller that sends it otherwise than in a header. */
    secret(): Secret {
        return this.#secret;
    }

    /** The redaction, by the credential's name where it has one. */
    redacted(): string {
        return this.#secret.redacted();
    }

    /** The redaction. */
    toString(): string {
        return this.redacted();
    }

    /** The redaction. */
    toJSON(): string {
        return this.redacted();
    }
}

inspectedAsRedacted(Credential);
