// What the headers of a post say of the request in its body.

import { textOf } from '@nightworksio/lunarlight-shared';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import { type Headers, header, headerValues } from '@nightworksio/lunarlight-http';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

/** The header that names the revision a request speaks, from `2025-06-18` on. */
export const VERSION_HEADER = 'MCP-Protocol-Version';

/** The header that names a request's method, from `2026-07-28` on. */
export const METHOD_HEADER = 'Mcp-Method';

/**
 * The header that names the tool, the prompt or the URI a request is of, from `2026-07-28` on.
 */
export const NAME_HEADER = 'Mcp-Name';

/** A name that is written as base64, between the two marks that say so. */
const ENCODED = /^=\?base64\?(.*)\?=$/s;

/** The value of the header `name`, where it is sent once. */
function once(headers: Headers, name: string): string | undefined {
    const [value, ...more] = headerValues(headers, name);
    return more.length === 0 ? value : undefined;
}

/**
 * What the headers of a post say of the request in its body: the revision it speaks, its method,
 * and the name of what it is of.
 *
 * Whatever stands before a server routes by the headers and the server answers the body, so from
 * `2026-07-28` on the two have to say the same, and an `Exchange` refuses a request where they do
 * not. A method or a name sent twice says neither: what routes by the last of the two and a server
 * that read the first would hold the request to two things. Its JSON and what Node's inspector
 * prints say which it holds, never what they say: a URI may hold a credential.
 */
export class Mirrored {
    readonly #version: string | undefined;
    readonly #method: string | undefined;
    readonly #name: string | undefined;

    private constructor(headers: Headers) {
        this.#version = header(headers, VERSION_HEADER);
        this.#method = once(headers, METHOD_HEADER);
        this.#name = named(once(headers, NAME_HEADER));
    }

    /** What `headers` say. */
    static of(headers: Headers): Mirrored {
        return new Mirrored(headers);
    }

    /**
     * The revision the request says it speaks, as it is written.
     *
     * @internal
     */
    version(): string | undefined {
        return this.#version;
    }

    /**
     * The request's method.
     *
     * @internal
     */
    method(): string | undefined {
        return this.#method;
    }

    /**
     * The name or the URI of what the request is of, as it reads.
     *
     * @internal
     */
    name(): string | undefined {
        return this.#name;
    }

    /** Which it holds. */
    toJSON(): { readonly version: boolean; readonly method: boolean; readonly name: boolean } {
        return {
            version: this.#version !== undefined,
            method: this.#method !== undefined,
            name: this.#name !== undefined,
        };
    }
}

inspectedAs(Mirrored, 'Mirrored', (one) => one.toJSON());

/**
 * The name `written` says: itself, or the UTF-8 it holds in base64 where it is marked as holding
 * it. Nothing where it is marked and holds none.
 */
function named(written: string | undefined): string | undefined {
    const encoded = written === undefined ? undefined : ENCODED.exec(written)?.[1];
    if (encoded === undefined) {
        return written;
    }
    const bytes = fromBase64(encoded);
    return bytes === undefined ? undefined : textOf(bytes);
}
