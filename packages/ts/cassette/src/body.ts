/** Why a body is not in the cassette, as the format spells it. */
export type Omission =
    /** It is longer than the client or the recorder keeps. */
    | 'too_long'
    /** It holds, or may hold, a secret that cannot be taken out of it. */
    | 'secret';

/** Both reasons. */
export const OMISSIONS: readonly Omission[] = Object.freeze(['too_long', 'secret']);

/** A body whose bytes are in the cassette. */
export interface Held {
    /** Every byte, in order. Empty where there was no body. */
    readonly bytes: Uint8Array;
    /** Whether scrubbing changed them, so that a signature or a digest over them does not hold. */
    readonly scrubbed: boolean;
}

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
    let escaped = false;
    const found: string[] = [];
    let from = 0;
    for (let at = 0; at < text.length; at += 1) {
        const character = text.charAt(at);
        const next = text.charAt(at + 1);
        const opens =
            json && !quoted && '{[,'.includes(character) && next !== '' && !'\r\n}]'.includes(next);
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
