// Writing a number and a list as a locale does, from the lines of `data.ts` that hold the data of
// ICU4X, which the Rust crate writes them with. Its README says what the lines hold.
import { lower } from '@nightworksio/lunarlight-shared';
import type { Tag } from '@nightworksio/lunarlight-locale';

import { lines } from './plural.ts';

/**
 * The fields of each line of `kind`, by each of its tags. A line with its tags alone says the
 * locales have nothing of their own of it, and has no fields.
 */
function byTag(kind: string): ReadonlyMap<string, readonly string[]> {
    const found = new Map<string, readonly string[]>();
    for (const [tags, rest] of lines(kind)) {
        for (const tag of tags.split(' ')) {
            found.set(tag, rest === '' ? [] : rest.split(';'));
        }
    }
    return found;
}

const DIGITS: ReadonlyMap<string, readonly string[]> = new Map(
    lines('digits').map(([system, digits]) => [system, Array.from(digits)]),
);
const NUMBERS = byTag('number');
const LISTS: ReadonlyMap<string, ReadonlyMap<string, readonly string[]>> = new Map(
    ['and', 'or', 'unit'].map((kind) => [kind, byTag(kind)]),
);

/**
 * What to look for a canonical locale as, in order: its language with its script and region, with
 * its script, with its region, and alone, then `und`. The lines are written so that the first of
 * them on a line answers as ICU4X answers the locale. A tag of no language, as one for private
 * use, is `und`, as ICU4X reads it.
 */
function candidates(locale: Tag): string[] {
    const language = locale.language ?? 'und';
    const script = locale.script === undefined ? '' : `-${lower(locale.script)}`;
    const region = locale.region === undefined ? '' : `-${lower(locale.region)}`;
    return [language + script + region, language + script, language + region, language, 'und'];
}

/** The fields of the first line about the locale, each candidate with `suffix`, where one is. */
function first(
    data: ReadonlyMap<string, readonly string[]>,
    tags: readonly string[],
    suffix = '',
): readonly string[] | undefined {
    for (const tag of tags) {
        const fields = data.get(tag + suffix);
        if (fields !== undefined) {
            return fields;
        }
    }
    return undefined;
}

/**
 * The numbering system a canonical locale asks for, `latn` of `ar-EG-u-nu-latn`, where it asks for
 * one: the one value of the key `nu` of its Unicode extension, which runs to the next singleton. A
 * key is of two characters, and each of its values of three to eight.
 */
function numbering(locale: Tag): string | undefined {
    const extensions = `-${locale.extensions ?? ''}`.split(/-(?=[0-9a-z]-)/);
    const unicode = extensions.find((extension) => extension.startsWith('u-')) ?? '';
    return /-nu-([0-9a-z]{3,8})(?![0-9a-z]|-[0-9a-z]{3})/.exec(unicode)?.[1];
}

/**
 * Whether there is a separator after the digit at `magnitude` of a number whose first digit is at
 * `upper`, as ICU4X's `grouper::check` has it: after each group of `primary` digits from the
 * point, then each of `secondary`, once there are at least `least` digits before the first, and
 * `fewest`. No locale has a size of 0, which ICU4X reads as a rule of its own, and the data is
 * checked for one.
 */
function separated(
    upper: number,
    magnitude: number,
    fewest: number,
    [primary, secondary, least]: readonly [number, number, number],
): boolean {
    const before = Math.max(fewest, least);
    return (
        magnitude >= primary &&
        upper >= primary + before - 1 &&
        magnitude % secondary === primary % secondary
    );
}

/**
 * A number, as `Decimal.toString` writes it, as the locale writes it: in its digits, with its
 * point, its separators and its signs. Its digits are in groups where there are at least `fewest`
 * before the first separator, and as many as the locale asks for.
 */
export function numberText(locale: Tag, number: string, fewest: number): string {
    const tag = locale.canonical();
    const tags = candidates(tag);
    const system = numbering(tag);
    let symbols = system === undefined ? undefined : first(NUMBERS, tags, `-u-nu-${system}`);
    if (symbols === undefined || symbols.length === 0) {
        symbols = first(NUMBERS, tags) as readonly string[];
    }
    const [own, point, separator, sizes, minus, minusAfter, plus, plusAfter] = symbols as [
        string,
        string,
        string,
        string,
        string,
        string,
        string,
        string,
    ];
    const digits = (system === undefined ? undefined : DIGITS.get(system)) ?? DIGITS.get(own);
    const digit = (character: string): string =>
        (digits as readonly string[])[Number(character)] as string;
    const sign = number.startsWith('-') ? '-' : number.startsWith('+') ? '+' : '';
    const [whole, fraction] = number.slice(sign.length).split('.') as [string, string?];
    const groups = sizes.split(',').map(Number) as [number, number, number];
    let text = '';
    for (let at = 0; at < whole.length; at++) {
        const magnitude = whole.length - 1 - at;
        text += digit(whole.charAt(at));
        if (separated(whole.length - 1, magnitude, fewest, groups)) {
            text += separator;
        }
    }
    if (fraction !== undefined) {
        text += point + Array.from(fraction).map(digit).join('');
    }
    if (sign === '-') {
        return minus + text + minusAfter;
    }
    return sign === '+' ? plus + text + plusAfter : text;
}

/**
 * Whether `item` is 11 alone, as Spanish reads it: 11, then digits in threes with a point before
 * each or none, then a comma and any digits, and no more digits, points or commas.
 */
function eleven(item: string): boolean {
    const found = /^11([0-9.]*)(?:,[0-9]*)?/.exec(item);
    // Its digits are read to their end, and a point or a comma after them is no number of 11.
    if (found === null || /^[.,]/.test(item.slice(found[0].length))) {
        return false;
    }
    const [first, ...rest] = (found[1] as string).split('.') as [string, ...string[]];
    return first.length % 3 === 0 && rest.every((group) => group.length === 3);
}

/** The letters and marks of Hebrew, as ICU4X's condition of a Hebrew list reads them. */
const HEBREW =
    /^[\u0591-\u05C9\u05D0-\u05EA\u05EF-\u05F4\uFB1D-\uFB36\uFB38-\uFB3C\uFB3E\uFB40\uFB41\uFB43\uFB44\uFB46-\uFB4F]/;

/** Whether `item` starts as `condition`, a name of a line of lists, asks: see the README. */
const CONDITIONS: ReadonlyMap<string, (item: string) => boolean> = new Map([
    // Spanish writes `e` for `y` before the sound of i: `i` or `hi`, not `hia` or `hie`.
    ['i', (item: string) => /^(?:[Ii]|[Hh][Ii](?![AEae]))/.test(item)],
    // And `u` for `o` before the sound of o: `o`, `ho`, `8`, and 11 alone, as in 11 or 11.000.
    ['o', (item: string) => /^(?:[Oo8]|[Hh][Oo])/.test(item) || eleven(item)],
    // Hebrew writes a hyphen after its `and` before a character that is no Hebrew letter or mark.
    ['not-hebrew', (item: string) => item !== '' && !HEBREW.test(item)],
]);

/** What a pattern of a list, `{0}, {1}`, writes between its two items, and after the second. */
function around(pattern: string): [string, string] {
    const second = pattern.indexOf('{1}');
    return [pattern.slice(3, second), pattern.slice(second + 3)];
}

/**
 * What a pattern of a line writes around the item `next`: that of another pattern where `next`
 * starts as its condition asks, as `{0} y {1}|i|{0} e {1}` does.
 */
function joined(pattern: string, next: string): [string, string] {
    const [plain, condition, other] = pattern.split('|') as [string, string?, string?];
    if (condition === undefined) {
        return around(plain);
    }
    const holds = CONDITIONS.get(condition) as (item: string) => boolean;
    return around(holds(next) ? (other as string) : plain);
}

/**
 * A list as the locale writes it: of things that all are (`and`), of which one is (`or`), or of
 * parts of one measure (`unit`). Any other style is `and`.
 */
export function listText(locale: Tag, items: readonly string[], style?: string): string {
    const data = LISTS.get(style === 'or' || style === 'unit' ? style : 'and') as ReadonlyMap<
        string,
        readonly string[]
    >;
    const [start, middle, end, pair] = first(data, candidates(locale.canonical())) as [
        string,
        string,
        string,
        string,
    ];
    const [one, two, ...rest] = items;
    if (one === undefined || two === undefined) {
        return one ?? '';
    }
    if (rest.length === 0) {
        const [between, after] = joined(pair, two);
        return one + between + two + after;
    }
    const last = rest.pop() as string;
    // As ICU4X writes a list, only the pattern of its end or of a pair has a condition, and only
    // that writes what is after its second item.
    let text = one + around(start)[0] + two;
    const [between] = around(middle);
    for (const item of rest) {
        text += between + item;
    }
    const [before, after] = joined(end, last);
    return text + before + last + after;
}
