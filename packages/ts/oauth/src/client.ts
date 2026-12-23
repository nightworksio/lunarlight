// The client a token is asked for by, and how it proves it is that client.

import { Authorization } from '@nightworksio/lunarlight-http';
import type { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { Failure } from './failure.ts';
import { type Encoding, Form, type Secrets, encoded } from './form.ts';

/** What a client assertion is, to the token endpoint (RFC 7523, section 2.2). */
export const CLIENT_ASSERTION_TYPE = 'urn:ietf:params:oauth:client-assertion-type:jwt-bearer';

/** How a client proves which it is. */
type Proof =
    | { readonly kind: 'nothing' }
    | { readonly kind: 'basic' | 'post' | 'assertion'; readonly secret: Secret };

/**
 * The client a token is asked for by: its id, and how it proves it is that client.
 *
 * Which proof a service takes is the service's to say, and its metadata lists them as
 * `token_endpoint_auth_methods_supported`. RFC 6749 asks every service to take
 * {@link Client.basic}; many take {@link Client.post} alone. A secret and an assertion are each a
 * `Secret`, so a client printed shows neither.
 */
export class Client {
    /** Its id, where it names one. */
    readonly id: string | undefined;
    readonly #proof: Proof;

    private constructor(id: string | undefined, proof: Proof) {
        this.id = id;
        this.#proof = proof;
    }

    /** A public client, which has no secret and names itself by `id` (RFC 6749, section 3.2.1). */
    static public(id: string): Client {
        return new Client(id, { kind: 'nothing' });
    }

    /** No client: the grant proves enough on its own, as a JWT-bearer grant may (RFC 7523, section 3). */
    static unnamed(): Client {
        return new Client(undefined, { kind: 'nothing' });
    }

    /**
     * The client `id`, sending `secret` in the `Authorization` header as HTTP Basic
     * (`client_secret_basic`). Each is form-encoded before they are joined, as RFC 6749 asks in
     * section 2.3.1.
     */
    static basic(id: string, secret: Secret): Client {
        return new Client(id, { kind: 'basic', secret });
    }

    /** The client `id`, sending `secret` in the body (`client_secret_post`). */
    static post(id: string, secret: Secret): Client {
        return new Client(id, { kind: 'post', secret });
    }

    /**
     * The client `id` where it is named, proving itself by `assertion`, a JWT (`private_key_jwt`,
     * `client_secret_jwt`, or a token another party issued it, which a federated credential
     * trusts, such as the one a CI job is given).
     */
    static assertion(id: string | undefined, assertion: Secret): Client {
        return new Client(id, { kind: 'assertion', secret: assertion });
    }

    /** The parameters it adds to a token request's body. */
    form(): Form {
        const proof = this.#proof;
        let form = new Form();
        if (this.id !== undefined && proof.kind !== 'basic') {
            form = form.add('client_id', this.id);
        }
        if (proof.kind === 'post') {
            form = form.add('client_secret', proof.secret);
        }
        if (proof.kind === 'assertion') {
            form = form
                .add('client_assertion_type', CLIENT_ASSERTION_TYPE)
                .add('client_assertion', proof.secret);
        }
        return form;
    }

    /**
     * The `Authorization` header it sends, where it sends one, its id and its secret each written
     * in `encoding`, as the body is, and its secret left empty where `secrets` says: `bad_setting`
     * where its id is empty, its secret is empty and sent, or HTTP Basic cannot carry them, so that
     * a client that proves itself so never asks without its proof.
     */
    authorization(encoding: Encoding, secrets: Secrets): SecretText | undefined {
        const proof = this.#proof;
        if (this.id === undefined || proof.kind !== 'basic') {
            return undefined;
        }
        const password = secrets === 'sent' ? proof.secret.expose() : '';
        // Each is form-encoded first (RFC 6749, section 2.3.1), so neither holds a `:` or a control
        // character by the time HTTP Basic carries them, and the writer writes them. Were the writer
        // to refuse them all the same, the request is refused here rather than sent without the
        // client's proof.
        const header =
            this.id === '' || (secrets === 'sent' && password === '')
                ? undefined
                : Authorization.basicHeader(
                      encoded(this.id, encoding),
                      // The encoded secret is derived from the client's, so the header is
                      // bound to the hosts the secret is.
                      proof.secret.derived(encoded(password, encoding)),
                  );
        if (header === undefined) {
            throw new Failure('bad_setting');
        }
        return header;
    }
}
