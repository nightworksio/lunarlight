// What stands where scrubbing took something out.
import { isWhite } from '@nightworksio/lunarlight-shared';
import { REDACTED } from '@nightworksio/lunarlight-secret';

/**
 * What stands in place of a secret, and of each credential scrubbing takes out: the marker of the
 * secret package, so a scan for it finds what any component took out.
 */
export { REDACTED };

/** The front of every marker, named or not: the marker without its closing bracket. */
const OPENED = REDACTED.slice(0, -1);

/**
 * The longest name a marker has, in characters. A text full of markers that do not end is not read
 * to its end for each of them.
 */
export const MOST_MARKER_CHARS = 128;

/** A text with markers in it, taken apart. */
export class Marked {
    /** What is around the markers: one more than there are markers. */
    readonly around: readonly string[];
    /** The markers. */
    readonly markers: readonly string[];

    constructor(text: string) {
        const around: string[] = [];
        const markers: string[] = [];
        // `text` up to `from` is taken apart, and up to `rest` it was looked at.
        let from = 0;
        let rest = 0;
        for (let at = text.indexOf(OPENED); at >= 0; at = text.indexOf(OPENED, rest)) {
            rest = at + OPENED.length;
            const end = text.charAt(rest) === ']' ? rest + 1 : named(text, rest);
            if (end !== undefined) {
                around.push(text.slice(from, at));
                markers.push(text.slice(at, end));
                from = rest = end;
            }
        }
        around.push(text.slice(from));
        this.around = around;
        this.markers = markers;
    }

    /** The markers that name a secret, as they are written. */
    named(): string[] {
        return this.markers.filter((marker) => marker !== REDACTED);
    }
}

/** Where the name of a marker that starts at `after`, past its opening, ends with its `]`. */
function named(text: string, after: number): number | undefined {
    if (text.charAt(after) !== ':') {
        return undefined;
    }
    let length = 0;
    let at = after + 1;
    for (const character of text.slice(at)) {
        if (character === ']') {
            return length === 0 ? undefined : at + 1;
        }
        if (length === MOST_MARKER_CHARS || isWhite(character)) {
            return undefined;
        }
        length += 1;
        at += character.length;
    }
    return undefined;
}

/** `text` with what `change` makes of each piece around its markers. */
export function outside(text: string, change: (piece: string) => string): string {
    const { around, markers } = new Marked(text);
    return around.map((piece, at) => change(piece) + (markers[at] ?? '')).join('');
}

/** Whether `text` is a marker and nothing else. */
export function alone(text: string): boolean {
    const { around } = new Marked(text);
    return around.length === 2 && around.every((piece) => piece === '');
}

/**
 * Whether `asked` is what `recorded` says, where a marker says nothing: it stands for any text, so
 * a replay needs none of the secrets.
 */
export function covers(recorded: string, asked: string): boolean {
    const between = [...new Marked(recorded).around];
    // The pieces around the markers are one more than the markers, so there is a first.
    const first = String(between.shift());
    const last = between.pop();
    if (last === undefined) {
        return first === asked;
    }
    if (
        !asked.startsWith(first) ||
        !asked.endsWith(last) ||
        asked.length < first.length + last.length
    ) {
        return false;
    }
    let rest = asked.slice(first.length, asked.length - last.length);
    // Where a text is not found, nothing after it is looked at.
    return between.every((text) => {
        const found = rest.indexOf(text);
        rest = rest.slice(found + text.length);
        return found !== -1;
    });
}
