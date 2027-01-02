// A token revoked at the service that issued it (RFC 7009).

import type { HttpRequest } from '@nightworksio/lunarlight-http';
import type { Secret } from '@nightworksio/lunarlight-secret';

import { failure } from './answer.ts';
import type { Client } from './client.ts';
import { unfailed } from './failure.ts';
import { type Built, type Encoding, Form, type Secrets, tried } from './form.ts';
import type { HttpResponse } from './http.ts';
import { type Preview, previewOf } from './preview.ts';
import { Sending } from './sending.ts';

/**
 * The request that revokes a token at a revocation endpoint (RFC 7009, section 2.1): a refresh
 * token, an access token, or one of a type an extension defines.
 *
 * A client revokes the tokens it was given once it has no more use for them, as when its user signs
 * out, so that none is left to be stolen. Its body is the `token`, its `token_type_hint` where it
 * gives one, any other parameter, and the client's parameters last, as the URL Standard writes a
 * form; the client proves itself as it does at the token endpoint. It is written as a
 * {@link Grant} is, and takes the same settings. Each method answers a new one. The legacy way of
 * revoking by `GET`, for a callback a browser runs (section 2.3), is not written: it sends the token
 * in a URL.
 */
export class Revocation {
    readonly #form: Built;
    readonly #added: Built;
    readonly #sending: Sending;

    private constructor(form: Built, added: Built, sending: Sending) {
        this.#form = form;
        this.#added = added;
        this.#sending = sending;
    }

    /** The revocation of `token`. */
    static of(token: Secret): Revocation {
        return new Revocation(
            tried(new Form(), (empty) => empty.add('token', token)),
            new Form(),
            Sending.DEFAULT,
        );
    }

    /**
     * It, saying what type of token it revokes, `hint`: `access_token` or `refresh_token`, or one an
     * extension registers. The service looks for the token among every type where the hint is
     * wrong, and may ignore it (RFC 7009, section 2.1).
     */
    tokenTypeHint(hint: string): Revocation {
        return this.#with('token_type_hint', hint);
    }

    /** It, with the parameter `name` set to `value`: one a service asks for that RFC 7009 does not define. */
    with(name: string, value: string): Revocation {
        return this.#with(name, value);
    }

    /**
     * It, written for an endpoint that may be plain `http` to any host, as
     * {@link Grant.allowingHttp} says. A revocation endpoint is `https` (RFC 7009, section 2), so
     * this is for a service on a network the caller trusts that serves no TLS.
     */
    allowingHttp(): Revocation {
        return this.#sent(this.#sending.allowingHttp());
    }

    /** It, writing its body's parameters in `names`' order, as {@link Grant.order} says. */
    order(names: readonly string[]): Revocation {
        return this.#sent(this.#sending.order(names));
    }

    /** It, writing its body, and the client's id and secret where it sends them in HTTP Basic, in `encoding`. */
    encoding(encoding: Encoding): Revocation {
        return this.#sent(this.#sending.encoding(encoding));
    }

    /**
     * It, reading no more than `bytes` of the answer, as {@link Grant.within} says: a refusal's body
     * is read for its code, and a success's not at all.
     */
    within(bytes: number): Revocation {
        return this.#sent(this.#sending.within(bytes));
    }

    /** It, saying who sends it by its `User-Agent`, `agent`, as {@link Grant.identified} says. */
    identified(agent: string): Revocation {
        return this.#sent(this.#sending.identified(agent));
    }

    /**
     * The request that revokes it at the revocation endpoint `endpoint` as `client`, whose answer
     * {@link Revocation.read} reads. It is written as {@link Grant.request} writes a token request:
     * a `POST` of a form that asks for JSON.
     *
     * It throws `bad_url` where `endpoint` is not one a credential may be sent to, and `bad_setting`
     * where the token or a value is empty, a parameter is named twice, its own and the client's
     * together, the order names one twice, or the agent cannot be sent.
     */
    request(endpoint: string, client: Client): HttpRequest {
        return this.#written(endpoint, client, 'sent');
    }

    /**
     * The request {@link Revocation.request} writes, with the token and the client's secret or
     * assertion left empty, as a {@link Preview}, as {@link Grant.preview} writes one. It throws what
     * the request throws but for an empty credential.
     */
    preview(endpoint: string, client: Client): Preview {
        return previewOf(this.#written(endpoint, client, 'emptied'));
    }

    /**
     * Whether `response` says the token is revoked: it answers where it is, and throws where it is
     * not.
     *
     * Any success is: the service answers `200` both for a token it revoked and for one it did not
     * know, whose revocation is done all the same, and what the body says is not read (RFC 7009,
     * section 2.2). Once it is, the token is never sent again.
     *
     * It throws `rate_limited` for `429` and `busy` for `503`, after which the token is still to be
     * taken as valid and its revocation asked again (section 2.2.1); and `refused` for any other status that is no
     * success, named by its code, such as `unsupported_token_type` for a service that does not
     * revoke access tokens or `invalid_client`.
     */
    static read(response: HttpResponse): void {
        const failed = failure(response);
        if (failed !== undefined) {
            throw failed;
        }
    }

    #written(endpoint: string, client: Client, secrets: Secrets): HttpRequest {
        return this.#sending.written(endpoint, client, secrets, () =>
            unfailed(this.#form).followedBy(unfailed(this.#added)).followedBy(client.form()),
        );
    }

    /** It, with `name` set to `value` once. */
    #with(name: string, value: string): Revocation {
        return new Revocation(
            this.#form,
            tried(this.#added, (added) => added.add(name, value)),
            this.#sending,
        );
    }

    /** It, sent as `sending` says. */
    #sent(sending: Sending): Revocation {
        return new Revocation(this.#form, this.#added, sending);
    }
}
