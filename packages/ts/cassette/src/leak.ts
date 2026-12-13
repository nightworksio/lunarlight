// The places in a cassette that still hold a credential: the check a cassette passes before anyone
// is handed it.
//
// What looks for a secret is redact's `Gate`, which shares no code with what removes one. What is
// the cassette's own is where it looks, and a credential in the clear, which a header or a body
// that tells of one carries.
import { textOf, utf8 } from '@nightworksio/lunarlight-bytes';
import type { Gate } from '@nightworksio/lunarlight-redact';

import { bytesOf } from './body.ts';
import type { Header, Recording } from './cassette.ts';
import { carries, masked } from './credentials.ts';
import { type Rewrite, rewritten } from './json.ts';

/**
 * Each place in `recording` that holds one of the secrets the gate of its exchange looks for, which
 * `gateOf` hands out by the exchange's index, or a credential in the clear. It says where, and never
 * what.
 */
export function leaks(gateOf: (index: number) => Gate, recording: Recording): string[] {
    const found: string[] = [];
    recording.exchanges.forEach(({ request, answer }, index) => {
        const gate = gateOf(index);
        if (gate.finds(utf8(request.url))) {
            found.push(`exchange ${index}, in the URL`);
        }
        const messages = typeof answer === 'string' ? [request] : [request, answer];
        messages.forEach(({ headers, body }, response) => {
            const of = response === 0 ? 'request' : 'response';
            for (const name of held(gate, headers)) {
                found.push(`exchange ${index}, in a header of the ${of}: ${name}`);
            }
            const bytes = bytesOf(body) ?? new Uint8Array();
            if (inClear(bytes) || gate.finds(bytes)) {
                found.push(`exchange ${index}, in the body of the ${of}`);
            }
        });
    });
    return found;
}

/** The name of each of `headers` that holds a secret, or a credential in the clear. */
function held(gate: Gate, headers: readonly Header[]): string[] {
    return headers
        .filter(
            ([name, value]) =>
                (carries(name) && masked(name, value) !== value) ||
                gate.finds(utf8(`${name}: ${value}`)),
        )
        .map(([name]) => name);
}

/** What tells of a header in JSON and changes nothing else. */
const TOLD: Rewrite = {
    text: (text) => text,
    takes: () => false,
    announces: carries,
};

/** Whether `body` is JSON that tells of a header and holds its credential: `{"name": "Cookie", …}`. */
function inClear(body: Uint8Array): boolean {
    const text = textOf(body);
    const told = text === undefined ? undefined : rewritten(text, TOLD);
    return told !== undefined && told !== text;
}
