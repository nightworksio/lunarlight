import type { Header } from './cassette.ts';

/** A request as `fetch` is handed one. */
export type Fetch = (input: string | URL | Request, init?: RequestInit) => Promise<Response>;

/** A request, as the code under test sent it. */
export interface Sent {
    /** The method, as `fetch` writes it: the standard ones in capitals. */
    readonly method: string;
    /** The URL as it was given, which may have a login or a fragment. */
    readonly url: string;
    /** Each header, in order. A `Headers` gives each name once, in small letters. */
    readonly headers: readonly Header[];
    readonly body: Uint8Array;
}

/** The methods `fetch` writes in capitals however they are given. */
const STANDARD = ['DELETE', 'GET', 'HEAD', 'OPTIONS', 'POST', 'PUT'];

/** `method` as `fetch` writes it. */
function normalised(method: string): string {
    const upper = method.toUpperCase();
    return STANDARD.includes(upper) ? upper : method;
}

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
        return {
            method: request.method,
            url: request.url,
            headers: listed(request.headers),
            body: new Uint8Array(await request.arrayBuffer()),
        };
    }
    const body = init.body ?? '';
    return {
        method: normalised(init.method ?? 'GET'),
        url: String(input),
        headers: listed(init.headers),
        body: new Uint8Array(await new Response(body).arrayBuffer()),
    };
}
