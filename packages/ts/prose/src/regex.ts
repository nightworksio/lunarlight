// A regular expression, told by its delimiters or by what it is written with. Nothing here runs
// one: each reader passes over the text once.

import { ALNUM, DIGITS, among, holdsAny, madeOf, spaced } from './written.ts';

/** The flags after the closing `/` that JavaScript and PCRE take. */
export const REGEX_FLAGS = 'ADJUXdgimsuvxy';

/** The characters a regular expression gives a meaning to. */
export const REGEX_META: string = String.raw`\^$.|?*+()[]{}`;

/** The letters that name a class of characters after a backslash. */
const CLASSES = 'dDwWsS';

/**
 * How many constructs of a regular expression a text without delimiters holds before it is called
 * one. One alone is in prose often enough: a sentence that ends in `...?`, a price that ends in
 * `$`.
 */
export const REGEX_SIGNALS = 2;

/**
 * Whether `text` is a regular expression: `/…/flags` with a character of {@link REGEX_META}
 * between the slashes, or a text without white space that holds {@link REGEX_SIGNALS} constructs
 * or more.
 */
export function isRegex(text: string): boolean {
    return isDelimited(text) || (!spaced(text) && signals(text) >= REGEX_SIGNALS);
}

/**
 * Whether `text` is `/body/flags`. The body runs to the last slash, so a slash in it needs no
 * escape to be read, and it holds a character with a meaning: `/usr/bin/` without one is a path,
 * which is asked before.
 *
 * No flag and no slash has a meaning, so a character with one anywhere in the text is in the body,
 * and a text with one slash alone has none.
 */
function isDelimited(text: string): boolean {
    return (
        text.startsWith('/') &&
        holdsAny(REGEX_META, text) &&
        madeOf(REGEX_FLAGS, text.slice(text.lastIndexOf('/') + 1))
    );
}

/** What the count of constructs holds between two characters of a text. */
interface Seen {
    /** The constructs counted. */
    found: number;
    /** Inside brackets, and whether they are negated or hold a range. */
    inside: boolean | undefined;
    /** Whether what was just read is what a quantifier follows. */
    atom: boolean;
    /** How many groups are open. */
    groups: number;
    /** Whether a `|` inside a group is counted. */
    piped: boolean;
}

/**
 * How many constructs of a regular expression `text` holds:
 *
 * - `^` first and `$` last;
 * - a backslash before a character of {@link REGEX_META} or a slash, or before the letter of a
 *   class (`\d`) that no letter or digit follows, as one follows the `\d` of `C:\data`;
 * - a class in brackets that is negated or holds a range, `[^"]`, `[a-z]`;
 * - a quantifier, `+`, `*`, `?` or `{2,3}`, after a class, a group, an escape or a dot;
 * - a group that says what it is, `(?:`;
 * - a `|` inside a group, counted once.
 *
 * What prose is written with counts nothing: brackets around a word, a `+` after a letter, a
 * `{0}`. The text is read a character at a time, so an escape takes one character of any width.
 */
export function signals(text: string): number {
    const units = Array.from(text);
    const seen: Seen = { found: 0, inside: undefined, atom: false, groups: 0, piped: false };
    // A backslash takes the character after it as itself, and a quantifier may follow that.
    let escaped = false;
    for (const [at, unit] of units.entries()) {
        if (escaped) {
            escaped = false;
        } else if (unit === '\\') {
            seen.found += isEscape(units, at + 1) ? 1 : 0;
            escaped = true;
            seen.atom = true;
        } else if (seen.inside === undefined) {
            outside(seen, unit, units, at);
        } else {
            within(seen, unit, units, at);
        }
    }
    return seen.found;
}

/**
 * Whether the backslash just before the character `at` of `units` is a construct: one before a
 * character with a meaning or a slash, or before the letter of a class that no letter or digit
 * follows.
 */
export function isEscape(units: readonly string[], at: number): boolean {
    const named = among(CLASSES, units[at]) && !among(ALNUM, units[at + 1]);
    return named || among(`/${REGEX_META}`, units[at]);
}

/**
 * Reads `unit`, the character `at` of `units`, inside brackets: a `]` ends the class, which
 * counts where it is negated or holds a range, and a `-` between two letters or digits makes a
 * range of it.
 */
function within(seen: Seen, unit: string, units: readonly string[], at: number): void {
    if (unit === ']') {
        seen.found += seen.inside ? 1 : 0;
        seen.inside = undefined;
        seen.atom = true;
    } else if (isRange(unit, units, at)) {
        seen.inside = true;
    }
}

/**
 * Whether `unit`, the character `at` of `units`, is a `-` that stands between two letters or
 * digits, as the one of a range does.
 */
export function isRange(unit: string, units: readonly string[], at: number): boolean {
    return unit === '-' && among(ALNUM, units[at - 1]) && among(ALNUM, units[at + 1]);
}

/**
 * Reads `unit`, the character `at` of `units`, outside brackets: counts it where it is a
 * construct, and keeps what the characters after it are read by. Nothing asks what a quantifier
 * follows before a class ends, and a `?` after a `(` follows nothing.
 */
function outside(seen: Seen, unit: string, units: readonly string[], at: number): void {
    const next = units[at + 1];
    const alternates = unit === '|' && seen.groups > 0;
    const counted =
        isAnchor(unit, at === 0, next === undefined) ||
        (seen.atom && isQuantifier(unit, units, at)) ||
        (unit === '(' && next === '?') ||
        (alternates && !seen.piped);
    seen.found += counted ? 1 : 0;
    seen.piped ||= alternates;
    seen.groups = depth(seen.groups, unit);
    seen.inside = unit === '[' ? next === '^' : undefined;
    seen.atom = unit === '.' || unit === ')';
}

/** Whether `unit` is a `^` that is `first` in its text or a `$` that is `last`. */
export function isAnchor(unit: string, first: boolean, last: boolean): boolean {
    return (unit === '^' && first) || (unit === '$' && last);
}

/**
 * Whether `unit`, the character `at` of `units`, is a quantifier: `+`, `*`, `?`, or a `{` with
 * bounds after it.
 */
export function isQuantifier(unit: string, units: readonly string[], at: number): boolean {
    return '+*?'.includes(unit) || (unit === '{' && bounds(units, at + 1));
}

/** How many groups are open after `unit` is read with `groups` open: never fewer than none. */
export function depth(groups: number, unit: string): number {
    if (unit === '(') {
        return groups + 1;
    }
    return unit === ')' ? Math.max(groups - 1, 0) : groups;
}

/**
 * Whether the bounds of a quantifier stand from the character `at` of `units`, just after a `{`:
 * `2}`, `2,}` or `2,3}`.
 */
export function bounds(units: readonly string[], at: number): boolean {
    const least = digitsFrom(units, at);
    const comma = at + least;
    const most = comma + (units[comma] === ',' ? 1 : 0);
    const end = most + digitsFrom(units, most);
    return least > 0 && units[end] === '}';
}

/** How many digits stand from the character `at` of `units`. */
function digitsFrom(units: readonly string[], at: number): number {
    let digits = 0;
    for (const unit of units.slice(at)) {
        if (!DIGITS.includes(unit)) {
            break;
        }
        digits += 1;
    }
    return digits;
}
