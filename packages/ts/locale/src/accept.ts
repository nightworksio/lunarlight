import { textOf } from '@nightworksio/lunarlight-bytes';

import { Range, lookup } from './range.ts';
import type { Tag } from './tag.ts';

/** What an `Accept-Language` header asks for (RFC 9110, 12.5.4). */
export class AcceptLanguage {
    /** How many entries of a header are read. A browser sends a few, and a stranger any number. */
    static readonly MOST_ENTRIES = 32;

    /** The ranges that are asked for, the most wanted first, and in the header's order beside that. */
    readonly ranges: readonly Range[];
    /**
     * The ranges that are not acceptable, which have a weight of zero. `*` is not among them: a
     * language nobody asked for is never chosen.
     */
    readonly refused: readonly Range[];

    private constructor(ranges: readonly Range[], refused: readonly Range[]) {
        this.ranges = ranges;
        this.refused = refused;
    }

    /**
     * Reads the value of the header. When it was sent more than once, join the values with a comma
     * first. An entry that cannot be read is passed over, as is everything after the first
     * {@link AcceptLanguage.MOST_ENTRIES}: a request is not refused for the language it asks for.
     */
    static read(header: string): AcceptLanguage {
        return AcceptLanguage.#of(header.split(',').slice(0, AcceptLanguage.MOST_ENTRIES));
    }

    /** The header whose entries are `texts`, each read with its weight, and nothing read of one that is none. */
    static #of(texts: readonly (string | undefined)[]): AcceptLanguage {
        const entries = texts
            .map((text) => (text === undefined ? undefined : entry(text)))
            .filter((read) => read !== undefined)
            .sort(([, one], [, other]) => other - one);
        return new AcceptLanguage(
            entries.filter(([, weight]) => weight > 0).map(([range]) => range),
            entries
                .filter(([range, weight]) => weight === 0 && range.text !== '*')
                .map(([range]) => range),
        );
    }

    /**
     * Reads the value of the header as bytes, as a server hands it over. An entry that is not UTF-8
     * is passed over as one that cannot be read, and counts towards the first
     * {@link AcceptLanguage.MOST_ENTRIES}, so a header is never refused for its bytes.
     */
    static readBytes(header: Uint8Array): AcceptLanguage {
        const texts: (string | undefined)[] = [];
        let start = 0;
        for (let at = 0; at <= header.length && texts.length < AcceptLanguage.MOST_ENTRIES; at++) {
            if (at === header.length || header[at] === 0x2c) {
                texts.push(textOf(header.subarray(start, at)));
                start = at + 1;
            }
        }
        return AcceptLanguage.#of(texts);
    }

    /** The one available tag that is best, as {@link lookup} chooses it, of those not refused. */
    lookup(available: readonly Tag[]): Tag | undefined {
        return lookup(
            this.ranges,
            available.filter((tag) => !this.#refuses(tag)),
        );
    }

    /** Whether the longest range that matches `tag` is refused: it is the one most about it. */
    #refuses(tag: Tag): boolean {
        return longest(this.refused, tag) > longest(this.ranges, tag);
    }
}

/** The length of the longest of `ranges` that matches `tag`, or -1 where none does. */
function longest(ranges: readonly Range[], tag: Tag): number {
    return Math.max(
        -1,
        ...ranges.filter((range) => range.matches(tag)).map(({ text }) => text.length),
    );
}

/** A range and its weight, in thousandths. */
function entry(text: string): [Range, number] | undefined {
    const semicolon = text.indexOf(';');
    const weight = semicolon < 0 ? 1000 : weighed(trimmed(text.slice(semicolon + 1)));
    if (weight === undefined) {
        return undefined;
    }
    try {
        return [Range.parse(trimmed(semicolon < 0 ? text : text.slice(0, semicolon))), weight];
    } catch {
        return undefined;
    }
}

/** The weight in `q=0.8`: from 0 to 1, with no more than three decimals. */
function weighed(parameter: string): number | undefined {
    const found = /^[qQ]=([01])(?:\.(\d{0,3}))?$/.exec(parameter);
    if (found === null) {
        return undefined;
    }
    const thousandths = Number((found[2] ?? '').padEnd(3, '0'));
    if (found[1] === '0') {
        return thousandths;
    }
    return thousandths === 0 ? 1000 : undefined;
}

/**
 * Without the spaces and tabs a header may have around an entry. Each end is read a character at
 * a time, where a pattern anchored at the end would be tried again from every character of a long
 * run.
 */
function trimmed(text: string): string {
    let start = 0;
    while (/[ \t]/.test(text.charAt(start))) {
        start += 1;
    }
    let end = text.length;
    while (/[ \t]/.test(text.charAt(end - 1))) {
        end -= 1;
    }
    return text.slice(start, end);
}
