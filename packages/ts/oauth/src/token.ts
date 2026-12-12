// The token a token endpoint answers with, read.

import { Credential } from '@nightworksio/lunarlight-http';
import { JsonNumber, type JsonObject } from '@nightworksio/lunarlight-json';
import { inspectedAs, Secret } from '@nightworksio/lunarlight-secret';

import { body, count, isCode, object, text } from './answer.ts';
import { Failure } from './failure.ts';
import type { HttpResponse } from './http.ts';

/**
 * A token a token endpoint gave (RFC 6749, section 5.1; RFC 8693, section 2.2.1).
 *
 * Every token in it is a `Secret`, named by the member it was read from, so a token shown anywhere
 * is shown as `[REDACTED:access_token]`.
 */
export class Token {
    /** The access token. */
    readonly accessToken: Secret;
    /** How the access token is sent, as the service names it: `Bearer` most often, in any case (RFC 6749, section 5.1). */
    readonly tokenType: string | undefined;
    /**
     * How long the access token lasts from when it was answered, in whole seconds, where the
     * service said. A negative lifetime is none, and one past the largest number held exactly is
     * that.
     */
    readonly expiresIn: number | undefined;
    /** The refresh token, where one was given and is not empty. */
    readonly refreshToken: Secret | undefined;
    /**
     * The ID token of OpenID Connect, where one was given and is not empty. It is handed over as it
     * came: checking its signature and its claims is the reader of JWTs' work.
     */
    readonly idToken: Secret | undefined;
    /** The scopes the token was given, joined by spaces, where the service said. */
    readonly scope: string | undefined;
    /** The type of the token a token exchange issued (RFC 8693, section 2.2.1). */
    readonly issuedTokenType: string | undefined;

    private constructor(fields: Read) {
        this.accessToken = fields.accessToken;
        this.tokenType = fields.tokenType;
        this.expiresIn = fields.expiresIn;
        this.refreshToken = fields.refreshToken;
        this.idToken = fields.idToken;
        this.scope = fields.scope;
        this.issuedTokenType = fields.issuedTokenType;
    }

    /**
     * The token `response` gives.
     *
     * A success that holds an `error` and no `access_token` is a refusal, as some services answer
     * one with `200`. A member whose value is `null` is read as absent.
     *
     * It throws `busy` for `429` and `503`; `refused` for any other status that is no success, or a
     * success that names an error; `too_large` where the body is longer than
     * {@link MOST_ANSWER_BYTES} or was dropped for being so; `malformed` where it is not one JSON
     * object, each member once, of the types RFC 6749 gives them; and `tokenless` where it holds no
     * `access_token`, or one that cannot be sent in a header: empty, or with a byte that is not
     * printable ASCII.
     */
    static read(response: HttpResponse): Token {
        const root = object(body(response));
        const access = text(root, 'access_token');
        if (access === undefined) {
            const code = text(root, 'error');
            if (code === undefined) {
                throw new Failure('tokenless');
            }
            throw new Failure('refused', {
                status: response.status,
                ...(isCode(code) ? { code } : {}),
            });
        }
        if (!sendable(access)) {
            throw new Failure('tokenless');
        }
        // In the order the Rust crate reads them, so the first that is wrong is the same.
        const tokenType = text(root, 'token_type');
        const expiresIn = lasts(root);
        const refreshToken = secret(root, 'refresh_token');
        const idToken = secret(root, 'id_token');
        return new Token({
            accessToken: Secret.named('access_token', access),
            tokenType,
            expiresIn,
            refreshToken,
            idToken,
            scope: text(root, 'scope'),
            issuedTokenType: text(root, 'issued_token_type'),
        });
    }

    /** What came with it, each token in it redacted: its JSON, and what Node's inspector prints. */
    toJSON(): object {
        return {
            accessToken: this.accessToken,
            tokenType: this.tokenType ?? null,
            expiresIn: this.expiresIn ?? null,
            refreshToken: this.refreshToken ?? null,
            idToken: this.idToken ?? null,
            scope: this.scope ?? null,
            issuedTokenType: this.issuedTokenType ?? null,
        };
    }
}

inspectedAs(Token, 'Token', (one) => one.toJSON());

/** What a token is read as, member by member. */
type Read = { readonly [Name in Exclude<keyof Token, 'toJSON'>]: Token[Name] };

function secret(root: JsonObject, name: string): Secret | undefined {
    const value = text(root, name);
    return value === undefined || value === '' ? undefined : Secret.named(name, value);
}

/**
 * The `expires_in` of `root`: its whole seconds, none for a negative count, or `malformed` where it
 * is there and is no whole number. A number written as a string of digits is read too, as some
 * services write it so.
 */
function lasts(root: JsonObject): number | undefined {
    const value = root.member('expires_in');
    if (value === undefined) {
        return undefined;
    }
    let written: string | undefined;
    if (value instanceof JsonNumber) {
        written = value.written;
    } else if (typeof value === 'string' && !value.startsWith('-')) {
        written = value;
    }
    const digits = written?.replace(/^-/, '');
    if (written === undefined || digits === undefined || !/^\d+$/.test(digits)) {
        throw new Failure('malformed');
    }
    return digits === written ? (count(digits) ?? Number.MAX_SAFE_INTEGER) : 0;
}

/**
 * Whether `token` may go in a header as it is: a `Credential`, as every credential written into a
 * header is, and without a space inside, which `Credential` takes, since an access token is sent as
 * a bearer token, one word of a token68's characters (RFC 6750, section 2.1), and a server would
 * read one with a space as a token and something after it.
 */
function sendable(token: string): boolean {
    if (token.includes(' ')) {
        return false;
    }
    try {
        Credential.of(Secret.of(token));
        return true;
    } catch {
        return false;
    }
}
