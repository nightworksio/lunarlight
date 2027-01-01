// The authorization code: the URL a browser is sent to, and the code it comes back with (RFC 6749,
// section 4.1; RFC 7636).

import { cut, thrownAs } from '@nightworksio/lunarlight-shared';
import { Form as Query, FormLimits } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';

import { secure, withQuery } from './address.ts';
import { isCode } from './answer.ts';
import { Failure } from './failure.ts';
import { Form } from './form.ts';
import type { State, Verifier } from './pkce.ts';

/** What a request is made of: what is written before the challenge, the challenge and what is added, and the first failure. */
interface Parts {
    readonly form: Form;
    readonly added: Form;
    readonly failed: Failure | undefined;
    readonly anywhere: boolean;
}

/**
 * What a browser is sent to the authorization endpoint with.
 *
 * Its parameters are written in one order: `response_type`, `client_id`, `state`,
 * `redirect_uri`, `scope`, `code_challenge` and `code_challenge_method`, then those added with
 * {@link Authorization.with}. Each method answers a new request.
 */
export class Authorization {
    readonly #parts: Parts;

    private constructor(parts: Parts) {
        this.#parts = parts;
    }

    /**
     * A request for a code for the client `clientId`, sending `state` and the challenge of
     * `verifier`. Each is what keeps the code to the browser that asked for it, so neither is left
     * out.
     */
    static of(clientId: string, state: State, verifier: Verifier): Authorization {
        const empty = new Authorization({
            form: new Form(),
            added: new Form(),
            failed: undefined,
            anywhere: false,
        });
        return new Authorization(
            empty.#changed((parts) => ({
                ...parts,
                form: parts.form
                    .add('response_type', 'code')
                    .add('client_id', clientId)
                    .add('state', state.secret),
                added: parts.added
                    .add('code_challenge', verifier.challenge())
                    .add('code_challenge_method', 'S256'),
            })),
        );
    }

    /**
     * It, naming `uri` as where the browser comes back to. It is sent again with the code, as
     * {@link Grant.authorizationCode} sends it.
     */
    redirectUri(uri: string): Authorization {
        const parts = this.#changed((parts) => ({
            ...parts,
            form: parts.form.add('redirect_uri', uri),
        }));
        return this.#next(
            uri.includes('#') ? { ...parts, failed: new Failure('bad_setting') } : parts,
        );
    }

    /** It, asking for `scope`: the scopes, joined by spaces. */
    scope(scope: string): Authorization {
        return this.#next(
            this.#changed((parts) => ({ ...parts, form: parts.form.add('scope', scope) })),
        );
    }

    /** It, with the parameter `name` set to `value`: OpenID Connect's `nonce`, or one a service asks for. */
    with(name: string, value: string): Authorization {
        return this.#next(
            this.#changed((parts) => ({ ...parts, added: parts.added.add(name, value) })),
        );
    }

    /**
     * It, written for an authorization endpoint that may be plain `http` to any host, and not to
     * this machine's alone.
     *
     * Where plain `http` to a host other than this machine is taken, it is a choice to send the
     * credential where whoever is on the way can read it: for a service on a network the caller
     * trusts that serves no TLS, such as one beside it on a private network or one a test starts.
     * A login, a fragment and any other scheme are refused all the same.
     */
    allowingHttp(): Authorization {
        return this.#next({ ...this.#parts, anywhere: true });
    }

    /**
     * The URL of the authorization endpoint `endpoint` with its parameters, after any query it has
     * (RFC 6749, section 3.1). It holds the state, and is handed to the browser alone.
     *
     * It throws `bad_url` where `endpoint` is not one a credential may be sent to, plain `http`
     * elsewhere than this machine among them unless {@link Authorization.allowingHttp} allows it,
     * and `bad_setting` where a value is empty, a parameter is named twice, or the redirect URI has
     * a fragment, which RFC 6749 refuses in section 3.1.2.
     */
    url(endpoint: string): Secret {
        const { form, added, failed, anywhere } = this.#parts;
        const url = secure(endpoint, false, anywhere);
        if (failed !== undefined) {
            throw failed;
        }
        return Secret.of(withQuery(url, form.followedBy(added).written('form')));
    }

    /** Its parts with `change` made, or with the failure it met: nothing is changed after the first. */
    #changed(change: (parts: Parts) => Parts): Parts {
        if (this.#parts.failed !== undefined) {
            return this.#parts;
        }
        try {
            return change(this.#parts);
        } catch (error) {
            return { ...this.#parts, failed: thrownAs(error, Failure) };
        }
    }

    /** A request of `parts`. */
    #next(parts: Parts): Authorization {
        return new Authorization(parts);
    }
}

/**
 * The most bytes of the parameters a browser comes back with that are read, as they are written. A
 * code and a state are a few hundred bytes, and a server reads a request's line to a few kilobytes;
 * this leaves room for a large one and bounds what a hostile one makes this read.
 */
export const MOST_CALLBACK_BYTES = 65_536;

/**
 * The most parameters a browser comes back with that are read. An answer holds a handful: the code,
 * the state, the issuer, an error and what describes it, and the few a service adds of its own.
 */
export const MOST_CALLBACK_FIELDS = 64;

/**
 * The code a browser came back with to `url`, the redirect URI with its query, checked against the
 * `state` it was sent with and, where the service names itself in its answer, `issuer` (RFC 9207).
 *
 * `url` is the whole URL, or the path and query the request names: what follows its first `?`, up
 * to a `#`, is read as the answer's parameters, as a form's fields are. Each value is held as a
 * secret while it is read, the code and the state among them, and the code is handed on as one.
 *
 * It throws `malformed` where its parameters are longer than {@link MOST_CALLBACK_BYTES}, more
 * than {@link MOST_CALLBACK_FIELDS}, or name one twice, before any is read; `wrong_state` where it
 * holds no state or another; `wrong_issuer` where `issuer` is given and the answer names no issuer
 * or another; `refused` where it holds an `error`, named by it where it is a code; and `malformed`
 * where there is no code.
 */
export function callback(url: string, state: State, issuer?: string): Secret {
    const query = cut(url, '?');
    // A URL with no query holds no state either.
    if (query === undefined) {
        throw new Failure('wrong_state');
    }
    const found = parameters(query[1].replace(/#[^]*/, ''));
    // No name is given twice, so the first value of a name is its only one.
    const get = (name: string): string | undefined => found.all(name)[0]?.expose();
    const returned = get('state');
    if (returned === undefined || !state.is(returned)) {
        throw new Failure('wrong_state');
    }
    if (issuer !== undefined && get('iss') !== issuer) {
        throw new Failure('wrong_issuer');
    }
    const error = get('error');
    if (error !== undefined) {
        throw new Failure('refused', isCode(error) ? { code: error } : {});
    }
    const code = get('code') ?? '';
    if (code === '') {
        throw new Failure('malformed');
    }
    return Secret.named('code', code);
}

/**
 * The parameters `query` holds, read as a form is within the callback's bounds. It throws
 * `malformed` where they are more than are read, and where one is named twice: which of its two
 * values is meant cannot be told, and one reader of the answer would take the first and another
 * the last.
 */
function parameters(query: string): Query {
    const limits = new FormLimits(MOST_CALLBACK_BYTES, MOST_CALLBACK_FIELDS);
    let found: Query;
    try {
        found = Query.read(query, limits);
    } catch {
        throw new Failure('malformed');
    }
    if (found.repeated() !== undefined) {
        throw new Failure('malformed');
    }
    return found;
}
