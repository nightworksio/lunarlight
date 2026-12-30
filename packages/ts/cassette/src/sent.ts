import { numbered, upper } from '@nightworksio/lunarlight-shared';
import { withoutCredentials } from '@nightworksio/lunarlight-problem';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import type { Header } from './cassette.ts';
import { Unanswered } from './unanswered.ts';

/** What `fetch` is asked for: an address, or a request with one. */
export type FetchInput = string | URL | Request;

/** A request as `fetch` is handed one. */
export type Fetch = (input: FetchInput, init?: RequestInit) => Promise<Response>;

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
    body: numbered(request.body.length, 'byte', 'bytes'),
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

/** Whether `input` names what a request can be made to. */
function isNamed(input: FetchInput): boolean {
    try {
        return input instanceof Request || Boolean(new Request(input));
    } catch {
        return false;
    }
}

/**
 * The request `fetch(input, init)` makes.
 *
 * The platform's own error of one it does not make quotes what it refuses: Node a header's value, a
 * URL and its login, a browser and a Worker a URL. Each may be a credential, and an error is
 * logged, so it is not handed on, and its place is said in words of this package's own.
 *
 * @throws {@link Unanswered} of the kind `unsendable`, where no request is made of them.
 */
export function requested(input: FetchInput, init?: RequestInit): Request {
    try {
        return new Request(input, init);
    } catch {
        const at = isNamed(input)
            ? 'its method, a header or another of its options'
            : 'its URL, which is none, or has a login in it';
        throw new Unanswered('unsendable', `fetch makes no request of it, for ${at}`);
    }
}

/**
 * What `fetch(input, init)` sends. A URL is taken as it was given, so that one with a login, which
 * `Request` refuses, is still a request a replay can refuse.
 *
 * @throws {@link Unanswered} as {@link requested} does, where `input` is a request and `init` holds
 * what none is made with.
 */
export async function sent(input: FetchInput, init: RequestInit = {}): Promise<Sent> {
    if (input instanceof Request) {
        const request = requested(input, init);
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
