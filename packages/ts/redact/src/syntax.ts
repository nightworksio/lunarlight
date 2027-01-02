// Reading a pattern into steps.
//
// What is read is what the Rust, PCRE and JavaScript engines read alike: no flags, no
// look-around, and classes that are ASCII. Anything else is refused rather than read as
// something near it.

import { utf8 } from '@nightworksio/lunarlight-shared';

import { type Like, anyOf, members, noneOf } from './bytes.ts';

/**
 * A step of a pattern: one that reads a byte, the one where the pattern has matched, or one that
 * reads none and leads on. Only a step that reads a byte has bytes to be asked about.
 */
export type Step = Reads | Matches | Passes;

/** What every step has. */
interface Linked {
    /** The steps after it, the preferred one first. */
    next: readonly Step[];
    /** The last place it was followed at, once it has been. */
    followed?: number;
}

/** A step that reads one byte. */
export interface Reads extends Linked {
    readonly is: 'byte';
    /** The bytes it reads. */
    readonly like: Like;
}

/** The step where the pattern has matched. */
export interface Matches extends Linked {
    readonly is: 'match';
}

/** A step that reads no byte: a choice, a group's edge or an anchor. */
export interface Passes extends Linked {
    readonly is: 'either' | 'open' | 'close' | 'start' | 'end';
}

/** A part of a pattern: the first of its steps, where `next` is the one after them. */
type Part = (next: Step) => Step;

/**
 * The most steps and copies there are. It keeps each engine quick, as `(a{1000}){1000}` is a
 * million, and the compiled pattern within the 64 KiB PCRE holds, where a class of bytes is 33.
 */
const MOST_STEPS = 1_800;
/** The deepest that groups go. */
const MOST_GROUP_DEPTH = 100;

const CLASSES: Readonly<Record<string, Like>> = {
    d: anyOf('0123456789'),
    w: members((byte) => /\w/.test(String.fromCodePoint(byte))),
    s: anyOf('\t\n\v\f\r '),
};

/** The first step of the pattern `source`. */
export function read(source: string): Step {
    let at = 0;
    let depth = 0;
    let grouped = false;
    let made = 0;

    const refuse = (reason: string): never => {
        throw new SyntaxError(`${reason} at ${at}`);
    };
    const count = () => {
        made++;
        if (made > MOST_STEPS) {
            refuse('it is too long');
        }
    };
    const step = (is: (Matches | Passes)['is'], next: readonly Step[]): Matches | Passes => {
        count();
        return { is, next };
    };
    /** What `pattern`, which is sticky, finds here, and then is past. */
    const eat = (pattern: RegExp): RegExpExecArray | null => {
        pattern.lastIndex = at;
        const found = pattern.exec(source);
        at += found?.[0].length ?? 0;
        return found;
    };

    const alternatives = (): Part => {
        const parts = [sequence()];
        while (eat(/\|/y)) {
            parts.push(sequence());
        }
        return (next) => {
            // Each alternative is a way to go, and the step that chooses it.
            parts.slice(1).forEach(count);
            return step(
                'either',
                parts.map((part) => part(next)),
            );
        };
    };

    const sequence = (): Part => {
        const parts: Part[] = [];
        while (at < source.length && !/[|)]/.test(source.charAt(at))) {
            parts.push(anchor() ?? repeated(single()));
        }
        return after(parts);
    };

    /** `^` or `$`, which only Rust lets be repeated, so a count after one is refused. */
    const anchor = (): Part | undefined => {
        const found = eat(/[$^]/y);
        return found ? (next) => step(found[0] === '^' ? 'start' : 'end', [next]) : undefined;
    };

    const single = (): Part => {
        if (eat(/\(/y)) {
            return group();
        }
        if (eat(/\[/y)) {
            return one(set());
        }
        if (eat(/\./y)) {
            return one(noneOf('\n'));
        }
        if (eat(/[*+?{]/y)) {
            return refuse('there is nothing to repeat');
        }
        // Outside of a class, a character that is several bytes is all of them.
        const wide = eat(/[^\0-\x7f]/uy);
        if (wide) {
            return after(Array.from(utf8(wide[0]), (byte) => one(only(byte))));
        }
        const like = character();
        return one(typeof like === 'number' ? only(like) : like);
    };

    const one = (like: Like): Part => {
        return (next) => {
            count();
            return { is: 'byte', like, next: [next] };
        };
    };

    const group = (): Part => {
        const first = !eat(/\?:/y) && !grouped;
        grouped ||= first;
        depth++;
        if (depth > MOST_GROUP_DEPTH) {
            refuse('it is too deep');
        }
        const part = alternatives();
        depth--;
        if (!eat(/\)/y)) {
            refuse('unclosed group');
        }
        return first ? (next) => step('open', [part(step('close', [next]))]) : part;
    };

    const repeated = (part: Part): Part => {
        // The digits are each read one way, so that a brace that is not closed is not tried
        // as many ways as its digits can be split.
        const found = eat(/([*+?])|\{(\d+)(?:,(\d*))?\}/y);
        if (!found) {
            return part;
        }
        const [, sign, fewest, highest] = found;
        const lazy = eat(/\?/y) !== null;
        const [least, most] = bounds(sign, fewest, highest);
        if (most < least) {
            refuse('the most is fewer than the least');
        }
        return (next) => {
            const either = (more: Step) => (lazy ? [next, more] : [more, next]);
            let first = next;
            if (most === Infinity) {
                first = step('either', []);
                first.next = either(part(first));
            }
            for (let copy = least; copy < most && most < Infinity; copy++) {
                count();
                first = step('either', either(part(first)));
            }
            for (let copy = 0; copy < least; copy++) {
                count();
                first = part(first);
            }
            if (most === 0) {
                // A part counted no times is still held, by PCRE, so it costs what it is once.
                part(next);
            }
            return first;
        };
    };

    /** The bytes between brackets. */
    const set = (): Like => {
        const inverted = eat(/\^/y) !== null;
        const likes: Like[] = [];
        do {
            // A bracket and a doubled sign within a class are an operation to some engines.
            if (at === source.length || eat(/[[\]]|&&|--|~~/y)) {
                refuse('a class that is empty, unclosed or read differently elsewhere');
            }
            likes.push(range());
        } while (!eat(/\]/y));
        return members((byte) => likes.some((like) => like(byte)) !== inverted);
    };

    const range = (): Like => {
        const first = character();
        if (typeof first !== 'number' || !eat(/-(?!\])/y)) {
            return typeof first === 'number' ? only(first) : first;
        }
        const last = character();
        if (typeof last !== 'number' || last < first) {
            return refuse('a range that goes nowhere');
        }
        return members((byte) => first <= byte && byte <= last);
    };

    /** The byte that is written here, or the class of bytes. */
    const character = (): number | Like => {
        const found = eat(/\\x([0-9A-Fa-f]{2})|\\([dswtnvfr])|\\([!-/:-@[-`{-~])|([\0-\x7f])/y);
        if (found === null) {
            return refuse('a character that is not ASCII');
        }
        // Each way it is written is one group, and the one that is there holds it.
        const [, hex, letter, sign, plain] = found;
        if (hex !== undefined) {
            return Number.parseInt(hex, 16);
        }
        if (letter !== undefined) {
            return CLASSES[letter] ?? Number('\t\n\v\f\r'.codePointAt('tnvfr'.indexOf(letter)));
        }
        if (plain === '\\') {
            refuse('an escape that is not known');
        }
        return Number((sign ?? plain)?.codePointAt(0));
    };

    const first = alternatives()(step('match', []));
    return at === source.length ? first : refuse('unopened group');
}

/**
 * The number `digits` writes, or the most steps there are where it is more. That many is too many
 * steps whatever it counts, and a number too long for a double would otherwise be no count at all.
 */
function capped(digits: string | undefined): number {
    return Math.min(Number(digits), MOST_STEPS);
}

/**
 * The least and the most of a count: of its `sign`, or of the `fewest` and the `highest` in its
 * braces, where `highest` is there if a comma is.
 */
function bounds(
    sign: string | undefined,
    fewest: string | undefined,
    highest: string | undefined,
): [number, number] {
    if (sign !== undefined) {
        return [Number(sign === '+'), sign === '?' ? 1 : Infinity];
    }
    const least = capped(fewest);
    if (highest === undefined) {
        return [least, least];
    }
    return [least, highest === '' ? Infinity : capped(highest)];
}

/** `parts`, one after another. */
function after(parts: readonly Part[]): Part {
    return (next) => parts.reduceRight((next, part) => part(next), next);
}

function only(byte: number): Like {
    return (other) => other === byte;
}
