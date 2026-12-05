// What the tests of more than one part share.
import type { Answered, Asked, Exchange, Header } from '../src/index.ts';
import { utf8 } from '../src/bytes.ts';

/** A GET of `url`, without headers or a body. */
export function asked(url: string, headers: readonly Header[] = []): Asked {
    return { method: 'GET', url, headers, body: { bytes: new Uint8Array(), scrubbed: false } };
}

/** A response of `status` with `body`, without headers. */
export function answered(status: number, body: string, headers: readonly Header[] = []): Answered {
    return { status, headers, body: { bytes: utf8(body), scrubbed: false } };
}

export function exchange(request: Asked, response: Answered): Exchange {
    return { request, answer: response };
}

/** `lines`, each a header written as `Name: value`. */
export function headers(...lines: string[]): Header[] {
    return lines.map((line) => {
        const at = line.indexOf(': ');
        return [line.slice(0, at), line.slice(at + 2)];
    });
}
