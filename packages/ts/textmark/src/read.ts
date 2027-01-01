import { byteLength, wellFormed } from '@nightworksio/lunarlight-shared';

import { CHECKED, LEAD, ascii, named } from './marker.ts';

/** A name a text holds, and where. */
export interface Mark {
    /** The name. */
    readonly name: string;
    /**
     * The bytes of the text that was read between its two markers, with every other marker among
     * them. To the text's end where its end is missing.
     */
    readonly range: readonly [start: number, end: number];
    /** The same, as bytes of {@link Reading.plain}. */
    readonly plain: readonly [start: number, end: number];
    /** What is between them, without any marker. */
    readonly said: string;
    /**
     * Whether the marker after it is there. Where it is not, the text was cut, or goes on where it
     * was not read.
     */
    readonly whole: boolean;
}

/**
 * What is wrong with a marker, by the name it has in every language: `cut`, a part of it is missing;
 * `changed`, it begins and ends as a marker does, and what it holds is not what its check says, or
 * names more than `MOST_NAME` bytes; and `unstarted`, it is the marker after a text, and the one
 * before it is not there.
 */
export type FaultKind = 'cut' | 'changed' | 'unstarted';

/** A marker that names nothing, and its bytes in the text that was read. */
export interface Fault {
    readonly kind: FaultKind;
    readonly range: readonly [start: number, end: number];
}

/** What a text holds. */
export interface Reading {
    /** The text without its markers, whole or not. */
    readonly plain: string;
    /** The names, in the order their texts begin. */
    readonly marks: readonly Mark[];
    /** The markers that name nothing, in the order of the text. */
    readonly faults: readonly Fault[];
}

/** Tag characters that follow each other, those of ASCII's signs and the one that ends a flag's. */
const RUN = /[\u{E0020}-\u{E007F}]+/gu;

/**
 * Where what one run holds, as ASCII, is parted: before each character that begins a marker, and
 * after each that ends one or, as the delete does, the tags of a flag.
 */
const BOUNDS = /(?=[()])|(?<=[|\u007F])/;

/** Where a text is, in its string and in its bytes. */
interface Place {
    readonly at: number;
    readonly bytes: number;
}

/** A mark whose end is not read yet. */
interface Open {
    readonly name: string;
    readonly from: number;
    /** Where it begins in the plain text. */
    readonly plain: Place;
    /** Where it ends in the text that was read, and in the plain text. */
    to?: readonly [number, Place];
}

/**
 * The names `text` holds, and where each is.
 *
 * An end closes the start nearest before it that has the same check and is not closed, whatever
 * else begins or ends between them: an end carries its name's check alone, which two names share
 * once in about sixteen million. The tags of a flag are no marker, and any other tag character that
 * is in no marker is a part of one that was cut.
 */
export function read(text: string): Reading {
    const reader = new Reader(wellFormed(text));
    return reader.reading();
}

class Reader {
    readonly #text: string;
    readonly #marks: Open[] = [];
    readonly #faults: Fault[] = [];
    /** The marks that are not closed, by their check, the nearest last. */
    readonly #open = new Map<string, Open[]>();
    #plain = '';
    #plainBytes = 0;
    /** Where the text is read: all before it is in the plain text, or is a marker. */
    #at = 0;
    #bytes = 0;

    constructor(text: string) {
        this.#text = text;
    }

    reading(): Reading {
        for (const { 0: tags, index } of this.#text.matchAll(RUN)) {
            let to = index;
            for (const signs of ascii(tags).split(BOUNDS)) {
                const from = to;
                // A tag character is two units.
                to += 2 * signs.length;
                const [first, last] = [signs.slice(0, 1), signs.slice(-1)];
                const begins = first === '(' || first === ')';
                // The tags of a flag are no marker, and what else has no beginning was cut.
                if (begins || last !== '\u007F') {
                    const whole = begins && last === '|';
                    this.#marker(from, to, whole ? first : '', signs.slice(1, -1));
                }
            }
        }
        this.#keep(this.#text.length);
        const end: readonly [number, Place] = [this.#bytes, this.#here()];
        const plain = this.#plain;
        const marks = this.#marks.map(({ name, from, plain: begins, to }): Mark => {
            const [until, ends] = to ?? end;
            return {
                name,
                range: [from, until],
                plain: [begins.bytes, ends.bytes],
                said: plain.slice(begins.at, ends.at),
                whole: to !== undefined,
            };
        });
        return { plain, marks, faults: this.#faults };
    }

    /** The end of the plain text so far. */
    #here(): Place {
        return { at: this.#plain.length, bytes: this.#plainBytes };
    }

    /** The text up to `to`, which is no marker. */
    #keep(to: number): void {
        const kept = this.#text.slice(this.#at, to);
        const bytes = byteLength(kept);
        this.#plain += kept;
        this.#plainBytes += bytes;
        this.#bytes += bytes;
        this.#at = to;
    }

    /** The marker from `from` to `to`: what it begins with, or nothing where it was cut, and what it holds. */
    #marker(from: number, to: number, first: string, held: string): void {
        // What was read before ends with a tag character, so this one is of the text between.
        const led = this.#text[from - 1] === LEAD;
        this.#keep(led ? from - 1 : from);
        const start = this.#bytes;
        this.#bytes += byteLength(this.#text.slice(this.#at, to));
        this.#at = to;
        const kind = first === '' ? 'cut' : this.#told(first, held, start);
        if (kind !== undefined) {
            this.#faults.push({ kind, range: [start, this.#bytes] });
        }
    }

    /** The marker that holds `held` opened, or the one it ends closed; or what is wrong with it. */
    #told(first: string, held: string, start: number): FaultKind | undefined {
        const long = Math.max(held.length - CHECKED, 0);
        const check = held.slice(long);
        if (first === '(') {
            const name = named(held.slice(0, long), check);
            if (name === undefined) {
                return 'changed';
            }
            const mark: Open = { name, from: this.#bytes, plain: this.#here() };
            this.#marks.push(mark);
            const open = this.#open.get(check) ?? [];
            open.push(mark);
            this.#open.set(check, open);
            return undefined;
        }
        if (held.length !== CHECKED) {
            return 'changed';
        }
        const mark = this.#open.get(check)?.pop();
        if (mark === undefined) {
            return 'unstarted';
        }
        mark.to = [start, this.#here()];
        return undefined;
    }
}
