import { numbered } from '@nightworksio/lunarlight-shared';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

/** Why a body is not in the cassette, as the format spells it. */
export type Omission =
    /** It is longer than the client or the recorder keeps. */
    | 'too_long'
    /** It holds, or may hold, a secret that cannot be taken out of it. */
    | 'secret';

/** Both reasons. */
export const OMISSIONS: readonly Omission[] = Object.freeze(['too_long', 'secret']);

/**
 * A body whose bytes are in the cassette.
 *
 * What issues a credential issues it here, so the bytes are held in a private field and read
 * through {@link Held.bytes}: a log of a body, JSON and `structuredClone` among the ways, shows
 * its length and nothing of what it says.
 */
export class Held {
    readonly #bytes: Uint8Array;
    /** Whether scrubbing changed them, so that a signature or a digest over them does not hold. */
    readonly scrubbed: boolean;

    constructor(bytes: Uint8Array, scrubbed = false) {
        this.#bytes = bytes;
        this.scrubbed = scrubbed;
    }

    /** Every byte, in order. Empty where there was no body. */
    get bytes(): Uint8Array {
        return this.#bytes;
    }
}

inspectedAs(Held, 'Held', (held) => ({
    bytes: numbered(held.bytes.length, 'byte', 'bytes'),
    scrubbed: held.scrubbed,
}));

/** A body that is not in the cassette, and why. */
export interface Left {
    readonly omitted: Omission;
}

/** The body of a request or a response. */
export type Body = Held | Left;

/** The bytes, or nothing where the body is not in the cassette. */
export function bytesOf(body: Body): Uint8Array | undefined {
    return 'bytes' in body ? body.bytes : undefined;
}

/**
 * `text` in the pieces it is written in, so that a diff shows what changed.
 *
 * JSON is told by its first character and not by parsing it: the pieces mean nothing to a reader,
 * and every writer must cut in the same places.
 */
export function pieces(text: string): string[] {
    const json = text.startsWith('{') || text.startsWith('[');
    let quoted = false;
    // Only what is quoted is escaped, and nothing is before the first character.
    let escaped = quoted;
    const found: string[] = [];
    let from = 0;
    for (const [at, character] of text.split('').entries()) {
        // Past the last character the next is empty, which every text includes, so nothing opens
        // there.
        const next = text.charAt(at + 1);
        const opens = json && !quoted && '{[,'.includes(character) && !'\r\n}]'.includes(next);
        if (opens || character === '\n') {
            found.push(text.slice(from, at + 1));
            from = at + 1;
        }
        quoted = quoted !== (character === '"' && !escaped);
        escaped = quoted && character === '\\' && !escaped;
    }
    if (from < text.length) {
        found.push(text.slice(from));
    }
    return found;
}
