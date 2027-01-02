import { lower as lowered } from '@nightworksio/lunarlight-shared';

import { TagError, textOf, tooLong } from './error.ts';
import { Tag, alphanumeric, cased, letters, singleton } from './tag.ts';

/**
 * What someone asks for: a language tag, or a pattern of one, such as `*-CH` for anything Swiss.
 *
 * It need not be a well-formed tag. A `*` after the first subtag changes nothing a range matches,
 * so it is left out: `de-*-DE` is `de-DE`.
 */
export class Range {
    /** The range, as it is written. */
    readonly text: string;

    private constructor(text: string) {
        this.text = text;
    }

    /**
     * Reads a range from bytes, as a header hands it over.
     *
     * @throws {@link TagError} of kind `too_long` for more than 128 bytes, whatever they hold,
     *   `not_utf8` for bytes that are not UTF-8, and otherwise as {@link Range.parse} refuses the
     *   text.
     */
    static fromBytes(bytes: Uint8Array): Range {
        return Range.parse(textOf(bytes));
    }

    /**
     * Reads a range.
     *
     * @throws {@link TagError} of kind `too_long` or `malformed`.
     */
    static parse(text: string): Range {
        if (tooLong(text)) {
            throw new TagError('too_long');
        }
        const kept: string[] = [];
        text.split('-').forEach((subtag, at) => {
            const known = at === 0 ? letters(subtag) : subtag.length <= 8 && alphanumeric(subtag);
            if (subtag !== '*' && (subtag === '' || !known)) {
                throw new TagError('malformed', subtag);
            }
            if (at === 0 || subtag !== '*') {
                kept.push(subtag);
            }
        });
        return new Range(cased(kept.join('-')));
    }

    /** The range that asks for `tag` and what is more specific than it. */
    static of(tag: Tag): Range {
        return new Range(tag.text);
    }

    /** The range, as it is written. */
    toString(): string {
        return this.text;
    }

    /**
     * Whether the range matches a tag, by extended filtering (RFC 4647, 3.3.2): `de-DE` matches
     * `de-Latn-DE` and `de-DE-1996`, and not `de`.
     */
    matches(tag: Tag): boolean {
        const subtags = tag.text.split('-');
        const [language, ...wanted] = this.text.split('-');
        if (language !== '*' && language !== subtags[0]) {
            return false;
        }
        // Each subtag that is wanted is looked for after the last one found, up to a singleton.
        let after = subtags.slice(1);
        return wanted.every((one) => {
            const same = (subtag: string) => lowered(one) === lowered(subtag);
            const at = after.findIndex((subtag) => same(subtag) || singleton(subtag));
            const subtag = after[at];
            after = after.slice(at + 1);
            return subtag !== undefined && same(subtag);
        });
    }

    /** The canonical form, when the range is a tag. */
    canonical(): string {
        try {
            return Tag.parse(this.text).canonical().text;
        } catch {
            return this.text;
        }
    }
}

/** The available tags that any of the ranges matches, in the order of the ranges. */
export function filter(ranges: readonly Range[], available: readonly Tag[]): Tag[] {
    let left = [...available];
    return ranges.flatMap((range) => {
        const found = left.filter((tag) => range.matches(tag));
        left = left.filter((tag) => !found.includes(tag));
        return found;
    });
}

/**
 * The one available tag that is best for someone who asks for `ranges`, their first choice first
 * (RFC 4647, 3.4).
 *
 * Each range is tried in full and then without its last subtags, before the next range is: `nl-BE`
 * is answered with `nl`, and never with `nl-NL`. A deprecated tag and its successor find each
 * other. A range that starts with `*` names no language, so it chooses none. Nothing is for the
 * caller to answer, with its default language.
 */
export function lookup(ranges: readonly Range[], available: readonly Tag[]): Tag | undefined {
    // The canonical form goes first, because it is the more specific of the two: `zh-yue-HK` is
    // `yue-HK`. As it is written it may still find `zh`.
    const canonical = available.map((tag) => tag.canonical().text);
    const written = available.map((tag) => tag.text);
    for (const range of ranges) {
        const at = nearest(range.canonical(), canonical) ?? nearest(range.text, written);
        if (at !== undefined) {
            return available[at];
        }
    }
    return undefined;
}

/** Where the tag is that is `range`, or the most that is left of it. */
function nearest(range: string, tags: readonly string[]): number | undefined {
    for (const text of shortened(range)) {
        const at = tags.indexOf(text);
        if (at >= 0) {
            return at;
        }
    }
    return undefined;
}

/**
 * The tags to look for, most specific first: each of `tags`, followed by what is left of it as
 * subtags are dropped from its end (RFC 4647, 3.4). `nl-BE` falls back to `nl`; put the language
 * everything is written in last. No tag is there twice.
 */
export function fallbacks(tags: readonly Tag[]): Tag[] {
    const seen = new Set<string>();
    const found: Tag[] = [];
    // What is left of a tag, cut where a subtag ends and not after a singleton, is a tag too: each
    // part of the grammar holds as many of its subtags as remain.
    for (const tag of tags.flatMap((one) => shortened(one.text).map((text) => Tag.parse(text)))) {
        if (!seen.has(tag.text)) {
            seen.add(tag.text);
            found.push(tag);
        }
    }
    return found;
}

/**
 * `text`, and what is left of it each time a subtag is dropped. What ends in the letter or digit
 * of an extension, or in an `x`, is passed over, because that says nothing by itself.
 */
export function shortened(text: string): string[] {
    const found = [text];
    // Each is a slice of the text and no text of its own, so a text of many subtags is not copied
    // once for each of them.
    for (let end = text.lastIndexOf('-'); end !== -1;) {
        const before = end === 0 ? -1 : text.lastIndexOf('-', end - 1);
        if (!singleton(text.slice(before + 1, end))) {
            found.push(text.slice(0, end));
        }
        end = before;
    }
    return found;
}
