// The places in a cassette that still hold a credential: the check a cassette passes before anyone
// is handed it.
//
// What looks for a secret is redact's `Gate`, which shares no code with what removes one. What is
// the cassette's own is where it looks, and a credential in the clear, which a header or a body
// that tells of one carries.
import { textOf, utf8 } from '@nightworksio/lunarlight-shared';
import type { Gate } from '@nightworksio/lunarlight-redact';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import { bytesOf } from './body.ts';
import type { Header, Recording } from './cassette.ts';
import { carries, masked, withholds } from './credentials.ts';
import { type Rewrite, rewritten } from './json.ts';
import * as messages from './messages.ts';

/** The part of an exchange a credential is in. */
export type Part = 'url' | 'header' | 'body';

/** A message of an exchange: what was asked, or what was answered. */
export type Side = 'request' | 'response';

/** Where in a cassette a credential is, which says itself as a sentence. */
export class Place implements Says {
    /** What it says, in no language. */
    readonly said: Said;
    /** The place of its exchange in the cassette, counted from 0. */
    readonly exchange: number;
    readonly part: Part;
    /** The message it is in. A URL is the request's. */
    readonly of: Side;
    /** The name of the header it is in, as it was sent. */
    readonly name: string | undefined;
    readonly #english: string;

    private constructor(
        message: Message,
        exchange: number,
        part: Part,
        of: Side = 'request',
        name?: string,
    ) {
        this.said = message.said;
        this.#english = message.english;
        this.exchange = exchange;
        this.part = part;
        this.of = of;
        this.name = name;
    }

    /** In the URL of `exchange`. */
    static url(exchange: number): Place {
        return new Place(messages.placeUrl(exchange), exchange, 'url');
    }

    /** In the header `name` of the message `of`. */
    static header(exchange: number, of: Side, name: string): Place {
        const message =
            of === 'request' ? messages.placeHeaderRequest : messages.placeHeaderResponse;
        return new Place(message(exchange, name), exchange, 'header', of, name);
    }

    /** In the body of the message `of`. */
    static body(exchange: number, of: Side): Place {
        const message = of === 'request' ? messages.placeBodyRequest : messages.placeBodyResponse;
        return new Place(message(exchange), exchange, 'body', of);
    }

    /** What it says, in English. */
    toString(): string {
        return this.#english;
    }
}

/**
 * Each place in `recording` that holds one of the secrets `gate` looks for, or a credential in the
 * clear but in the headers `shown`, which a test keeps. It says where, and never what.
 */
export function leaks(gate: Gate, recording: Recording, shown: readonly string[]): Place[] {
    const found: Place[] = [];
    recording.exchanges.forEach(({ request, answer }, index) => {
        if (gate.finds(utf8(request.url))) {
            found.push(Place.url(index));
        }
        const sides = typeof answer === 'string' ? [request] : [request, answer];
        sides.forEach(({ headers, body }, response) => {
            const of = response === 0 ? 'request' : 'response';
            for (const name of held(gate, headers, shown)) {
                found.push(Place.header(index, of, name));
            }
            const bytes = bytesOf(body) ?? new Uint8Array();
            if (inClear(bytes) || gate.finds(bytes)) {
                found.push(Place.body(index, of));
            }
        });
    });
    return found;
}

/** Each of `lines` on a line of its own, after the sentence they follow. */
export function listed(lines: readonly { toString(): string }[]): string {
    return lines.map((line) => `\n- ${String(line)}`).join('');
}

/** The name of each of `headers` that holds a secret, or a credential in the clear. */
function held(gate: Gate, headers: readonly Header[], shown: readonly string[]): string[] {
    return headers
        .filter(
            ([name, value]) =>
                (carries(name, shown) && masked(name, value) !== value) ||
                gate.finds(utf8(`${name}: ${value}`)),
        )
        .map(([name]) => name);
}

/** What tells of a header in JSON and changes nothing else. */
const TOLD: Rewrite = {
    text: (text) => text,
    takes: () => false,
    announces: withholds,
};

/** Whether `body` is JSON that tells of a header and holds its credential: `{"name": "Cookie", …}`. */
function inClear(body: Uint8Array): boolean {
    const text = textOf(body);
    const told = text === undefined ? undefined : rewritten(text, TOLD);
    return told !== undefined && told !== text;
}
