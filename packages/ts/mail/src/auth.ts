// How a dialogue signs in to a server: `AUTH` by one SASL mechanism, its credential held as a
// secret in every line that carries it.

import { base64, utf8 } from '@nightworksio/lunarlight-bytes';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { MailError } from './error.ts';

/** A SASL mechanism the dialogue signs in by, as `AUTH` and `EHLO` name it. */
export type Mechanism = 'PLAIN' | 'LOGIN' | 'XOAUTH2';

/**
 * How a session signs in, once the connection is secured.
 *
 * It holds the credential as a {@link Secret}, so its string, its JSON and what an inspector
 * prints show the redaction, and every line that carries the credential holds it as a secret.
 */
export class Auth {
    /** The mechanism. */
    readonly mechanism: Mechanism;
    /** The user name. */
    readonly username: string;
    readonly #credential: Secret;

    private constructor(mechanism: Mechanism, username: string, credential: Secret) {
        this.mechanism = mechanism;
        this.username = username;
        this.#credential = credential;
    }

    /**
     * `AUTH PLAIN` as `username` with `password` (RFC 4616). It throws a `bad_credentials`
     * {@link MailError} where either holds a NUL, which parts them in the mechanism's message.
     */
    static plain(username: string, password: Secret): Auth {
        if (username.includes('\0') || password.expose().includes('\0')) {
            throw new MailError('bad_credentials');
        }
        return new Auth('PLAIN', username, password);
    }

    /**
     * `AUTH LOGIN` as `username` with `password`. It throws a `bad_credentials`
     * {@link MailError} where either is empty, which the mechanism cannot send: an empty line is how
     * a client cancels it.
     */
    static login(username: string, password: Secret): Auth {
        if (username === '' || password.expose() === '') {
            throw new MailError('bad_credentials');
        }
        return new Auth('LOGIN', username, password);
    }

    /**
     * `AUTH XOAUTH2` as `username` with the access token `token`. It throws a `bad_credentials`
     * {@link MailError} where either holds a `\x01`, which parts the mechanism's message.
     */
    static xoauth2(username: string, token: Secret): Auth {
        if (username.includes('\x01') || token.expose().includes('\x01')) {
            throw new MailError('bad_credentials');
        }
        return new Auth('XOAUTH2', username, token);
    }

    /** @internal The `AUTH` line it starts with, its credential in an initial response where it sends one there (RFC 4954 §4). */
    first(): SecretText {
        const credential = this.#credential.expose();
        switch (this.mechanism) {
            case 'PLAIN':
                return SecretText.of('AUTH PLAIN ')
                    .thenSecret(this.#encoded(`\0${this.username}\0${credential}`))
                    .then('\r\n');
            case 'LOGIN':
                return SecretText.of('AUTH LOGIN\r\n');
            case 'XOAUTH2':
                return SecretText.of('AUTH XOAUTH2 ')
                    .thenSecret(
                        this.#encoded(`user=${this.username}\x01auth=Bearer ${credential}\x01\x01`),
                    )
                    .then('\r\n');
        }
    }

    /** @internal The user name in base64, which `LOGIN` sends when asked. */
    usernameLine(): SecretText {
        return SecretText.of(`${base64(utf8(this.username))}\r\n`);
    }

    /** @internal The password in base64, which `LOGIN` sends when asked. */
    passwordLine(): SecretText {
        return SecretText.of(this.#encoded(this.#credential.expose())).then('\r\n');
    }

    /** The mechanism, the user name and the credential's redaction. */
    toJSON(): object {
        return { mechanism: this.mechanism, username: this.username, credential: this.#credential };
    }

    /** A secret holding `value` in base64, named as the credential is. */
    #encoded(value: string): Secret {
        const encoded = base64(utf8(value));
        const { name } = this.#credential;
        return name === undefined ? Secret.of(encoded) : Secret.named(name, encoded);
    }
}

Object.defineProperty(Auth.prototype, Symbol.for('nodejs.util.inspect.custom'), {
    value(
        this: Auth,
        _depth: number,
        options: object,
        inspect: (value: unknown, options: object) => string,
    ): string {
        return `Auth ${inspect(this.toJSON(), options)}`;
    },
});
