// A pattern a configuration writes for a bot's title, read as the Rust crate `lunarlight-version`
// reads it, whose `pattern` module says why each rule is as it is; and the size of a bump.

import { longerThan, lower, MOST_U64 } from '@nightworksio/lunarlight-shared';
import { Glob, Options } from '@nightworksio/lunarlight-glob';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import { type Bump, MOST_TITLE_BYTES, bare } from './bump.ts';
import * as messages from './messages.ts';

/**
 * The most bytes of a pattern, in UTF-8: as many as the longest title that is read. A longer one
 * is refused before it is read.
 */
export const MOST_PATTERN_BYTES = 1024;

/** One part of a pattern: a character, an ASCII letter in either case, or what a mark stands for. */
type Part = { readonly character: string } | 'any' | 'package' | 'from' | 'to';

/** The placeholders a pattern names, as it writes them, in the order a repeated one is named. */
const PLACEHOLDERS = ['package', 'from', 'to'] as const;

/**
 * How a pattern's glob is read: over a name, so a `/` in a title is a character like any other;
 * with slots for the versions, each a word; and with escapes for the characters a glob would read
 * otherwise.
 */
const OPTIONS = new Options().segments(false).slots(true).escapes(true);

/** Why a text is not a bump pattern, the same in every language. */
export type PatternKind = 'too_long' | 'unclosed' | 'unknown' | 'repeated' | 'no_package';

/**
 * Why a text is not a bump pattern. It holds no more of the pattern than the name of a placeholder
 * it does not know or names twice: a pattern is a configuration's, not a stranger's.
 */
export class PatternError extends Error implements Says {
    override readonly name = 'PatternError';
    /** What it says, in no language. */
    readonly said: Said;
    /** What is wrong, the same in every language. */
    readonly kind: PatternKind;
    /** The placeholder an `unknown` or a `repeated` refusal names, as written. */
    readonly placeholder: string | undefined;

    /** @internal */
    constructor(kind: PatternKind, placeholder?: string) {
        const message = says(kind, placeholder);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.placeholder = placeholder;
    }
}

/** What a refusal says, in the crate's words. */
function says(kind: PatternKind, placeholder: string | undefined): Message {
    switch (kind) {
        case 'too_long':
            return messages.patternTooLong(MOST_PATTERN_BYTES);
        case 'unclosed':
            return messages.patternUnclosed();
        case 'unknown':
            return messages.patternUnknown(String(placeholder));
        case 'repeated':
            return messages.patternRepeated(String(placeholder));
        case 'no_package':
            return messages.patternNoPackage();
    }
}

/**
 * A pattern a bot's title is read by: `{package}` for the package, `{from}` for the version it goes
 * from, `{to}` for the version it goes to, `*` for any run of characters, and every other character
 * for itself, ASCII letters in either case.
 */
export class BumpPattern {
    /** The pattern, as written. */
    readonly text: string;
    readonly #glob: Glob;
    /** The part each wildcard of the glob is of, in order. */
    readonly #wildcards: readonly Part[];

    /**
     * The pattern `text` writes. Throws a {@link PatternError}: `too_long` past
     * {@link MOST_PATTERN_BYTES}, then the first placeholder `unclosed` or `unknown` as written,
     * then one `repeated`, `package` before `from` before `to`, and last `no_package`.
     */
    constructor(text: string) {
        if (longerThan(text, MOST_PATTERN_BYTES)) {
            throw new PatternError('too_long');
        }
        const parts = partsOf(text);
        const repeated = PLACEHOLDERS.find(
            (placeholder) => parts.filter((part) => part === placeholder).length > 1,
        );
        if (repeated !== undefined) {
            throw new PatternError('repeated', repeated);
        }
        if (!parts.includes('package')) {
            throw new PatternError('no_package');
        }
        this.text = text;
        const [glob, wildcards] = written(parts);
        // A pattern at its most bytes is a glob of twice as many at most, each character escaped,
        // which is fewer than a glob reads.
        this.#glob = Glob.with(glob, OPTIONS);
        this.#wildcards = wildcards;
    }

    /**
     * The bump `title` names, where the whole of it matches: each part, from the first, takes the
     * shortest run that lets the rest match, and a version the whole run up to white space.
     * `undefined` where it does not match, and for a title past {@link MOST_TITLE_BYTES} bytes.
     */
    read(title: string): Bump | undefined {
        if (longerThan(title, MOST_TITLE_BYTES)) {
            return undefined;
        }
        // Lower-cased as ASCII, each character stays where it is, so each run is the title's.
        const captures = this.#glob.captures(lower(title));
        if (captures === undefined) {
            return undefined;
        }
        // Where the package starts and ends: its `?` and the `*` after it. Every pattern names its
        // package, so both are set below.
        let first = -1;
        let last = 0;
        let from: string | undefined;
        let to: string | undefined;
        for (const [at, { start, end }] of Array.from(captures).entries()) {
            const part = this.#wildcards[at];
            if (part === 'package') {
                first = first < 0 ? start : first;
                last = end;
            } else if (part === 'from') {
                from = bare(title.slice(start, end));
            } else if (part === 'to') {
                to = bare(title.slice(start, end));
            }
        }
        return { package: title.slice(first, last), from, to };
    }
}

/**
 * The parts `text` writes, in order. A placeholder is what stands between a `{` and the first `}`
 * after it, as the crate reads one, and a `{` with no `}` after it opens one it never closes.
 */
function partsOf(text: string): Part[] {
    const parts: Part[] = [];
    for (const token of tokensOf(text)) {
        const part = partOf(token);
        // Two runs of anything side by side match what one does, and the first takes none.
        if (part !== 'any' || parts.at(-1) !== 'any') {
            parts.push(part);
        }
    }
    return parts;
}

/** A placeholder of a pattern, by the name between its braces. */
interface Placeholder {
    readonly name: string;
}

/**
 * The tokens `text` is read as, one at a time: a placeholder, from a `{` up to the first `}` after
 * it, or one character. A `{` with no `}` after it is refused where it stands, after what comes
 * before it, so the text is read once and no `}` is looked for again.
 */
function* tokensOf(text: string): Generator<string | Placeholder> {
    // Where the placeholder being passed over ends.
    let after = 0;
    let place = 0;
    for (const character of text) {
        const at = place;
        place += character.length;
        if (at < after) {
            continue;
        }
        if (character !== '{') {
            yield character;
            continue;
        }
        const end = text.indexOf('}', place);
        if (end === -1) {
            throw new PatternError('unclosed');
        }
        yield { name: text.slice(place, end) };
        after = end + 1;
    }
}

/**
 * The part the token `token` of a pattern is: the placeholder it names, where it is one, a run of
 * anything for `*`, or the character it is.
 */
function partOf(token: string | Placeholder): Part {
    if (typeof token !== 'string') {
        const known = PLACEHOLDERS.find((placeholder) => placeholder === token.name);
        if (known === undefined) {
            throw new PatternError('unknown', token.name);
        }
        return known;
    }
    return token === '*' ? 'any' : { character: token };
}

/**
 * The glob `parts` are matched by, and the part each of its wildcards is of: each character
 * lower-cased as ASCII, `?` and `\` escaped, which the glob reads as a wildcard and an escape; the
 * package a `?`, one character, and a `*`, as few more as the rest lets it, but where any run
 * follows it, which takes those; and each version a word of its name.
 */
function written(parts: readonly Part[]): readonly [string, Part[]] {
    let glob = '';
    const wildcards: Part[] = [];
    for (const [at, part] of parts.entries()) {
        if (part === 'any') {
            glob += '*';
            wildcards.push(part);
        } else if (part === 'package') {
            const alone = parts[at + 1] === 'any';
            glob += alone ? '?' : '?*';
            wildcards.push(...(alone ? [part] : [part, part]));
        } else if (typeof part === 'string') {
            glob += `{${part}:word}`;
            wildcards.push(part);
        } else {
            const { character } = part;
            glob += character === '?' || character === '\\' ? `\\${character}` : lower(character);
        }
    }
    return [glob, wildcards];
}

/** How far a bump moves its package, as the crate's `Step` names it. */
export type Size = 'same' | 'patch' | 'minor' | 'major';

/** The step each of a version's first three numbers names. */
const SIZES: readonly Size[] = ['major', 'minor', 'patch'];

/**
 * How far `bump` moves its package where the scheme of its versions is not known: the first of the
 * major, the minor and the patch number that moved, a number a version does not have read as zero,
 * or `same` where none did. `undefined` where the bump says no version it goes from or to, or either
 * is not one to three numbers joined by dots and nothing else.
 */
export function bumpSize(bump: Bump): Size | undefined {
    const from = numbers(bump.from);
    const to = numbers(bump.to);
    if (from === undefined || to === undefined) {
        return undefined;
    }
    const moved = SIZES.findIndex((_, index) => (from[index] ?? 0n) !== (to[index] ?? 0n));
    return moved < 0 ? 'same' : SIZES[moved];
}

/**
 * The numbers of `version`, where it is one to three of them joined by dots, each no more than the
 * crate's unsigned 64 bits hold.
 */
function numbers(version: string | undefined): bigint[] | undefined {
    if (version === undefined) {
        return undefined;
    }
    const parts = version.split('.');
    if (parts.length > SIZES.length) {
        return undefined;
    }
    const read = parts.map((part) => (/^\d+$/.test(part) ? BigInt(part) : undefined));
    return read.every((number): number is bigint => number !== undefined && number <= MOST_U64)
        ? read
        : undefined;
}
