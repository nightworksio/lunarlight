import { upper } from '@nightworksio/lunarlight-bytes';
import { withoutCredentials } from '@nightworksio/lunarlight-problem';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import type { Header } from './cassette.ts';

/** A request as `fetch` is handed one. */
export type Fetch = (input: string | URL | Request, init?: RequestInit) => Promise<Response>;

/** The methods `fetch` writes in capitals however they are given. */
const STANDARD: ReadonlySet<string> = new Set(['DELETE', 'GET', 'HEAD', 'OPTIONS', 'POST', 'PUT']);

/** `method` as `fetch` writes it, matching a standard one in the case of ASCII alone. */
function normalised(method: string): string {
    const capitals = upper(method);
    return STANDARD.has(capitals) ? capitals : method;
}

/**
 * A request, as the code under test sent it.
 *
 * Its URL may carry a login and its headers and body a credential, so each is held in a private
 * field and read through its accessor: a log of a request, JSON and `structuredClone` among the
 * ways, shows the method and the URL without credentials, a header by its name and the body by its
 * length.
 */
export class Sent {
    /** The method, as `fetch` writes it: the standard ones in capitals. */
    readonly method: string;
    readonly #url: string;
    readonly #headers: readonly Header[];
    readonly #body: Uint8Array;

    constructor(
        method: string,
        url: string,
        headers: readonly Header[] = [],
        body: Uint8Array = new Uint8Array(),
    ) {
        this.method = normalised(method);
        this.#url = url;
        this.#headers = Object.freeze([...headers]);
        this.#body = body;
    }

    /** The URL as it was given, which may have a login or a fragment. */
    get url(): string {
        return this.#url;
    }

    /** Each header, in order. A `Headers` gives each name once, in small letters. */
    get headers(): readonly Header[] {
        return this.#headers;
    }

    get body(): Uint8Array {
        return this.#body;
    }
}

inspectedAs(Sent, 'Sent', (request) => ({
    method: request.method,
    url: withoutCredentials(request.url),
    headers: request.headers.map(([name]) => name),
    body: `${request.body.length} ${request.body.length === 1 ? 'byte' : 'bytes'}`,
}));

/** Each of `headers`, in order. */
function listed(headers: HeadersInit | undefined): Header[] {
    if (headers instanceof Headers) {
        return [...headers];
    }
    return Array.isArray(headers)
        ? headers.map(([name, value]) => [name, value])
        : Object.entries(headers ?? {});
}

/**
 * What `fetch(input, init)` sends. A URL is taken as it was given, so that one with a login, which
 * `Request` refuses, is still a request a replay can refuse.
 */
export async function sent(input: string | URL | Request, init: RequestInit = {}): Promise<Sent> {
    if (input instanceof Request) {
        const request = new Request(input, init);
        return new Sent(
            request.method,
            request.url,
            listed(request.headers),
            new Uint8Array(await request.arrayBuffer()),
        );
    }
    const body = init.body ?? '';
    return new Sent(
        init.method ?? 'GET',
        String(input),
        listed(init.headers),
        new Uint8Array(await new Response(body).arrayBuffer()),
    );
}
