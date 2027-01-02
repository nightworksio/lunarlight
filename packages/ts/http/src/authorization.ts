// The credentials of one `Authorization` value, as RFC 9110 writes them and the Rust crate's
// `Authorization` reads them: a scheme, matched without regard to case, and the token68 or the
// parameters it carries, each held as a secret; and the one value of the `Basic` scheme a client
// sends, written as `Authorization::basic_header` writes it.

import { cut, longerThan, lower, textOf, trimmed, utf8 } from '@nightworksio/lunarlight-shared';
import { base64, fromBase64 } from '@nightworksio/lunarlight-encoding';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { parameterIn, quotedAt, tokenAt } from './field.ts';
import type { Headers } from './retry.ts';

/**
 * The parameters of credentials from `from` of `text` on, each name in lower case: nothing where
 * one is named twice, there are more than {@link Authorization.MOST_PARAMETERS}, or the text is not
 * wholly in the grammar.
 */
function parametersAt(text: string, from: number): (readonly [string, Secret])[] | undefined {
    const parameters: (readonly [string, Secret])[] = [];
    let at = skip(text, from, BETWEEN);
    while (at < text.length) {
        const name = tokenAt(text, at);
        const equals = name === undefined ? at : skip(text, name[1], SPACE);
        if (name === undefined || text[equals] !== '=') {
            return undefined;
        }
        const start = skip(text, equals + 1, SPACE);
        const said = text[start] === '"' ? quotedAt(text, start + 1) : tokenAt(text, start);
        const named = lower(name[0]);
        if (
            said === undefined ||
            parameters.some(([held]) => held === named) ||
            parameters.length === Authorization.MOST_PARAMETERS
        ) {
            return undefined;
        }
        parameters.push([named, Secret.of(said[0])]);
        // A parameter is followed by a `,`, which the next turn passes over, or by the end.
        const after = skip(text, said[1], SPACE);
        if (after < text.length && text[after] !== ',') {
            return undefined;
        }
        at = skip(text, after, BETWEEN);
    }
    return parameters;
}

/** The credentials of one `Authorization` value. */
export class Authorization {
    /** The most bytes of an `Authorization` value that are read. */
    static readonly MOST_BYTES: number = 16 << 10;
    /** The most parameters read on one credential. */
    static readonly MOST_PARAMETERS = 16;

    readonly #scheme: string;
    readonly #token68: Secret | undefined;
    readonly #parameters: readonly (readonly [string, Secret])[];

    private constructor(
        scheme: string,
        token68: Secret | undefined,
        parameters: readonly (readonly [string, Secret])[],
    ) {
        this.#scheme = scheme;
        this.#token68 = token68;
        this.#parameters = parameters;
    }

    /**
     * One `Authorization` value read as RFC 9110 writes credentials; nothing where it is longer than
     * {@link Authorization.MOST_BYTES}, has more than {@link Authorization.MOST_PARAMETERS}
     * parameters or one named twice, or is not wholly in the grammar.
     */
    static parse(value: string): Authorization | undefined {
        if (longerThan(value, Authorization.MOST_BYTES)) {
            return undefined;
        }
        const text = trimmed(value, ' \t');
        const scheme = tokenAt(text, 0);
        if (scheme === undefined) {
            return undefined;
        }
        let at = scheme[1];
        if (at === text.length) {
            return new Authorization(scheme[0], undefined, []);
        }
        if (text[at] !== ' ' && text[at] !== '\t') {
            return undefined;
        }
        at = skip(text, at, SPACE);
        const rest = text.slice(at);
        if (/^[A-Za-z0-9\-._~+/]+=*$/.test(rest)) {
            return new Authorization(scheme[0], Secret.of(rest), []);
        }
        const parameters = parametersAt(text, at);
        return parameters === undefined
            ? undefined
            : new Authorization(scheme[0], undefined, parameters);
    }

    /**
     * The credentials `headers` carry: those of the one `Authorization` field, and nothing where
     * there is none, where there are two, or where it is no credential.
     */
    static read(headers: Headers): Authorization | undefined {
        const sent = headers.filter(([name]) => lower(name) === 'authorization');
        const [one] = sent;
        return one === undefined || sent.length > 1 ? undefined : Authorization.parse(one[1]);
    }

    /** The scheme, as it was written. */
    scheme(): string {
        return this.#scheme;
    }

    /** Whether the credentials are of `scheme`, whatever the case of either. */
    is(scheme: string): boolean {
        return lower(this.#scheme) === lower(scheme);
    }

    /** The token68 the credentials carry in place of parameters, where they carry one. */
    token68(): Secret | undefined {
        return this.#token68;
    }

    /** The value of the parameter `name`, whatever its case, where it was written. */
    parameter(name: string): Secret | undefined {
        return parameterIn(this.#parameters, name);
    }

    /** Every parameter, in the order written, each name in lower case. */
    parameters(): readonly (readonly [string, Secret])[] {
        return [...this.#parameters];
    }

    /** The bearer token: the token68 of credentials of the `Bearer` scheme, in any case. */
    bearer(): Secret | undefined {
        return this.is('Bearer') ? this.#token68 : undefined;
    }

    /**
     * The value of an `Authorization` field of the `Basic` scheme (RFC 7617): `Basic `, then `user`,
     * `:` and `password` as UTF-8 in base64, padded. Nothing where `user` holds a `:`, which a service
     * reads as the end of the user, or where either holds one of ASCII's control characters, which
     * RFC 7617 refuses in both. The encoded pair holds the password, so it is a secret made from
     * it: shown by the password's name where it has one, and bound to the hosts the password is
     * bound to.
     */
    static basicHeader(user: string, password: Secret): SecretText | undefined {
        if (user.includes(':') || controlled(user) || controlled(password.expose())) {
            return undefined;
        }
        const encoded = base64(utf8(`${user}:${password.expose()}`));
        return SecretText.of('Basic ').andSecret(password.derived(encoded));
    }

    /**
     * The user and the password of credentials of the `Basic` scheme, in any case: its token68 read
     * as base64, padded as it writes it, and parted at the first `:`; nothing where it is no such
     * pair in UTF-8.
     */
    basic(): readonly [Secret, Secret] | undefined {
        const token = this.is('Basic') ? this.#token68?.expose() : undefined;
        const decoded = token === undefined ? undefined : fromBase64(token);
        const text = decoded === undefined ? undefined : textOf(decoded);
        const pair = text === undefined ? undefined : cut(text, ':');
        return pair === undefined ? undefined : [Secret.of(pair[0]), Secret.of(pair[1])];
    }
}

/** Whether `text` holds one of ASCII's control characters, which RFC 7617 refuses in Basic. */
function controlled(text: string): boolean {
    for (const character of text) {
        const point = Number(character.codePointAt(0));
        if (point < 0x20 || point === 0x7f) {
            return true;
        }
    }
    return false;
}

/** The spaces between the parts of a parameter. */
const SPACE: ReadonlySet<string> = new Set([' ', '\t']);

/** The spaces and commas between two parameters. */
const BETWEEN: ReadonlySet<string> = new Set([' ', '\t', ',']);

/**
 * Where the characters of `these` from `at` of `text` end. The end of the text, where no character
 * is, is none of them.
 */
function skip(text: string, at: number, these: ReadonlySet<string>): number {
    let end = at;
    while (these.has(text.charAt(end))) {
        end++;
    }
    return end;
}
