// Which headers received from elsewhere are shown, and what of their values is, as the Rust crate's
// `ShownHeaders` has it.

import { lower } from '@nightworksio/lunarlight-shared';
import { Secret, SecretText, withheld } from '@nightworksio/lunarlight-secret';

import { isToken } from './field.ts';
import type { Headers } from './retry.ts';
import { opensWithAScheme, readsAsKey, withholdsHeader } from './withheld.ts';

/** Why a header is not added to {@link ShownHeaders}, or taken from them. */
export type ShownHeadersFault = 'name' | 'credential';

/** What each refusal says, worded as the Rust crate words it. */
const SAYS: Readonly<Record<ShownHeadersFault, string>> = {
    name: 'a header that is shown is named by a token of RFC 9110',
    credential: 'a header that carries a credential by its name is never shown',
};

/**
 * Why a header is not added to {@link ShownHeaders}, or taken from them: `name` where it is no token
 * of RFC 9110, and `credential` where a header of that name carries one. It says nothing of the
 * name, which may be a value given by mistake.
 */
export class ShownHeadersError extends Error {
    override readonly name = 'ShownHeadersError';
    /** The refusal's name, the same in every language. */
    readonly kind: ShownHeadersFault;

    /** @internal */
    constructor(kind: ShownHeadersFault) {
        super(SAYS[kind]);
        this.kind = kind;
    }
}

/** What parts the words of a header's value, as the grammars of HTTP write it between two of them. */
const PARTS = /([ \t,;=/"()<>@?#])/u;

/**
 * The headers received from elsewhere whose values are shown where they are printed, each other
 * redacted.
 *
 * The {@link ShownHeaders.STANDARD} ones say something about the message itself, such as
 * `Content-Type` and `Date`, or which format and language its sender asks for: `Accept`,
 * `Accept-Encoding` and `Accept-Language`. An application adds a header of its own, takes one away,
 * or begins with {@link ShownHeaders.NONE}; a name is read in any case. {@link receivedHeaders}
 * takes the set, where a message is received.
 *
 * A name is no promise of what is in the value, as a sender may put any text into an `Accept`. So
 * two things no set loosens: a value that reads as a credential, or a word of one that is a key, is
 * held as a secret under any name; and a header that carries a credential by its name, as
 * `withholdsHeader` tells one, is refused when it is added.
 */
export class ShownHeaders {
    /** The headers shown where nobody says which. */
    static readonly STANDARD: ShownHeaders = new ShownHeaders([
        'accept',
        'accept-encoding',
        'accept-language',
        'allow',
        'content-encoding',
        'content-length',
        'content-type',
        'date',
        'deprecation',
        'last-modified',
        'retry-after',
        'sunset',
    ]);

    /** No header at all: every received value is redacted. */
    static readonly NONE: ShownHeaders = new ShownHeaders([]);

    readonly #names: readonly string[];

    private constructor(names: readonly string[]) {
        this.#names = Object.freeze([...names]);
    }

    /**
     * The same, and the header `name`.
     *
     * @throws {ShownHeadersError} where `name` is no token of RFC 9110, or a header of that name
     *   carries a credential
     */
    with(name: string): ShownHeaders {
        const lowered = read(name);
        // As it was given: a capital cuts a name into its words.
        if (withholdsHeader(name)) {
            throw new ShownHeadersError('credential');
        }
        return this.#names.includes(lowered) ? this : new ShownHeaders([...this.#names, lowered]);
    }

    /**
     * The same, but the header `name`, where it was among them.
     *
     * @throws {ShownHeadersError} where `name` is no token of RFC 9110: no header is called so, and
     *   the one that was meant would still be shown
     */
    without(name: string): ShownHeaders {
        const taken = read(name);
        return new ShownHeaders(this.#names.filter((shown) => shown !== taken));
    }

    /** Whether the header `name` is one of them, in any case. */
    shows(name: string): boolean {
        return this.#names.includes(lower(name));
    }

    /** Their names, in lower case, each that was added after the standard ones. */
    names(): readonly string[] {
        return this.#names;
    }
}

/**
 * The headers of a message that came from elsewhere, each value held so that what prints it, as
 * `shownHeaders` does, shows no more than `shown` lets it: a secret unless its header is one of
 * those, and its value reads as no credential.
 */
export function receivedHeaders(
    headers: Headers,
    shown: ShownHeaders = ShownHeaders.STANDARD,
): [name: string, value: SecretText][] {
    return headers.map(([name, value]) => [
        name,
        // One added in small letters may be received with capitals that say that it carries a
        // credential.
        shown.shows(name) && !withholdsHeader(name) ? held(value) : secret(value),
    ]);
}

/** `name`, a token of RFC 9110, in lower case. */
function read(name: string): string {
    if (!isToken(name)) {
        throw new ShownHeadersError('name');
    }
    return lower(name);
}

/** `value`, a secret. */
function secret(value: string): SecretText {
    return new SecretText([new Secret(value)]);
}

/**
 * `value`, of a header that is shown: a secret where it reads as a credential or holds one, and
 * otherwise plain, but for each word of it that is a key.
 */
function held(value: string): SecretText {
    if (opensWithAScheme(value) || withheld(value) !== value) {
        return secret(value);
    }
    // The words, and between each two what parts them.
    const words = value.split(PARTS);
    return new SecretText(
        words.map((word, at) => (at % 2 === 0 && readsAsKey(word) ? new Secret(word) : word)),
    );
}
