// The credentials of one `Authorization` value, as RFC 9110 writes them and the Rust crate's
// `Authorization` reads them: a scheme, matched without regard to case, and the token68 or the
// parameters it carries, each held as a secret.

import { fromBase64, lower, textOf, utf8 } from '@nightworksio/lunarlight-bytes';
import { Secret } from '@nightworksio/lunarlight-secret';

import { quotedAt, tokenAt } from './field.ts';
import type { Headers } from './retry.ts';
import { trimmed } from './trim.ts';

/** The credentials of one `Authorization` value. */
export class Authorization {
    /** The most bytes of an `Authorization` value that are read. */
    static readonly MOST_BYTES = 16 << 10;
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
        if (utf8(value).length > Authorization.MOST_BYTES) {
            return undefined;
        }
        const text = trimmed(value, /[ \t]/);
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
        at = skip(text, at, ' \t');
        const rest = text.slice(at);
        if (/^[A-Za-z0-9\-._~+/]+=*$/.test(rest)) {
            return new Authorization(scheme[0], Secret.of(rest), []);
        }
        const parameters: (readonly [string, Secret])[] = [];
        for (;;) {
            at = skip(text, at, ' \t,');
            if (at === text.length) {
                return new Authorization(scheme[0], undefined, parameters);
            }
            const name = tokenAt(text, at);
            const equals = name === undefined ? at : skip(text, name[1], ' \t');
            if (name === undefined || text[equals] !== '=') {
                return undefined;
            }
            const start = skip(text, equals + 1, ' \t');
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
            at = skip(text, said[1], ' \t');
            if (at < text.length) {
                if (text[at] !== ',') {
                    return undefined;
                }
                at += 1;
            }
        }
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
        const wanted = lower(name);
        return this.#parameters.find(([held]) => held === wanted)?.[1];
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
     * The user and the password of credentials of the `Basic` scheme, in any case: its token68 read
     * as base64, padded as it writes it, and parted at the first `:`; nothing where it is no such
     * pair in UTF-8.
     */
    basic(): readonly [Secret, Secret] | undefined {
        const token = this.is('Basic') ? this.#token68?.expose() : undefined;
        const decoded = token === undefined ? undefined : fromBase64(token);
        const text = decoded === undefined ? undefined : textOf(decoded);
        const colon = text?.indexOf(':') ?? -1;
        return text === undefined || colon < 0
            ? undefined
            : [Secret.of(text.slice(0, colon)), Secret.of(text.slice(colon + 1))];
    }
}

/** Where the characters of `these` from `at` of `text` end. */
function skip(text: string, at: number, these: string): number {
    let end = at;
    while (end < text.length && these.includes(text.charAt(end))) {
        end++;
    }
    return end;
}
