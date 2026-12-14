// Changes to a text, each the bytes it replaces and what it puts there, as the Rust crate's `Edits`
// are.

import { inspectedAs } from '@nightworksio/lunarlight-secret';
import { lossy, utf8 } from '@nightworksio/lunarlight-bytes';

import { JsonError } from './error.ts';

/**
 * One change: the bytes `range` of the text, counted in its UTF-8 from 0 and up to but not
 * including the end, replaced by `text`. What Node's inspector and its JSON show is the range and
 * how many bytes replace it, never the text: it may be a credential on its way into a file.
 */
export class Replacement {
    readonly range: readonly [number, number];
    readonly text: string;

    /** @internal */
    constructor(range: readonly [number, number], text: string) {
        this.range = range;
        this.text = text;
    }

    /** Its range, and how many bytes replace it. */
    toJSON(): { readonly range: readonly [number, number]; readonly bytes: number } {
        return { range: this.range, bytes: utf8(this.text).length };
    }
}

inspectedAs(Replacement, 'Replacement', (one) => one.toJSON());

/**
 * Changes to a text, kept in the order of the bytes they replace, as an editor's buffer or a file
 * written once takes them. Each edit of a document is planned as these, so a caller that keeps its
 * own positions replays them, and {@link apply} makes them.
 */
export class Edits {
    readonly #replacements: Replacement[] = [];

    /**
     * Replaces the bytes from `start` up to `end` with `text`. Two replacements of the same range,
     * or two insertions at one byte, are made in the order they are given.
     */
    replace(start: number, end: number, text: string): void {
        const after = this.#replacements.findIndex(
            ({ range }) => range[0] > start || (range[0] === start && range[1] > end),
        );
        const at = after < 0 ? this.#replacements.length : after;
        this.#replacements.splice(at, 0, new Replacement([start, end], text));
    }

    /** Adds every replacement of `other`, each where its range belongs. */
    extend(other: Edits): void {
        for (const { range, text } of other.#replacements) {
            this.replace(range[0], range[1], text);
        }
    }

    /** Each replacement, in the order of the bytes it replaces. */
    replacements(): readonly Replacement[] {
        return [...this.#replacements];
    }

    /** Whether there is no change. */
    isEmpty(): boolean {
        return this.#replacements.length === 0;
    }

    /** How many bytes a text of `length` is once the replacements are made. */
    lengthAfter(length: number): number {
        return this.#replacements.reduce(
            (sum, { range, text }) => sum + utf8(text).length - (range[1] - range[0]),
            length,
        );
    }

    /**
     * `text` with every replacement made.
     *
     * @throws {JsonError} `range` where a replacement is not within the text, does not start and
     * end where a character does, or overlaps the one before it
     */
    apply(text: string): string {
        return lossy(this.applied(utf8(text)));
    }

    /**
     * The bytes `bytes` with every replacement made, as {@link apply} makes them.
     *
     * @internal
     */
    applied(bytes: Uint8Array): Uint8Array {
        const parts: Uint8Array[] = [];
        let from = 0;
        for (const { range, text } of this.#replacements) {
            const [start, end] = range;
            const fits =
                from <= start && start <= end && boundary(bytes, start) && boundary(bytes, end);
            if (!fits) {
                throw new JsonError('range', bytes, start);
            }
            parts.push(bytes.subarray(from, start), utf8(text));
            from = end;
        }
        parts.push(bytes.subarray(from));
        return joined(parts);
    }

    /** How many replacements there are, and not what they put in. */
    toJSON(): { readonly replacements: readonly Replacement[] } {
        return { replacements: this.#replacements };
    }
}

inspectedAs(Edits, 'Edits', (edits) => edits.toJSON());

/** `parts`, one after another. */
export function joined(parts: readonly Uint8Array[]): Uint8Array {
    const out = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0));
    let at = 0;
    for (const part of parts) {
        out.set(part, at);
        at += part.length;
    }
    return out;
}

/** Whether a character of `bytes` starts at `at`, or `at` is their end. */
function boundary(bytes: Uint8Array, at: number): boolean {
    if (!Number.isInteger(at) || at < 0 || at > bytes.length) {
        return false;
    }
    // A byte that goes on a character is `10` in its two highest bits.
    return at === bytes.length || ((bytes[at] ?? 0) & 0xc0) !== 0x80;
}
