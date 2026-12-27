// What a request sends, for a test to compare: a request keeps its parts from whatever walks it, and
// what it says of itself leaves out what a credential may be in.
import { type HttpRequest, exposedBody } from '../src/index.ts';

/** Every part of `request` as it is sent, each secret in it exposed. */
export function partsOf(request: HttpRequest): Record<string, unknown> {
    return {
        method: request.method,
        url: request.url.expose(),
        headers: request.headers.map(([name, value]) => [name, value.expose()]),
        body: exposedBody(request),
        mostBytes: request.mostBytes,
        repeatable: request.repeatable,
        carries: request.carries,
    };
}
