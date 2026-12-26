// The lines rustfmt writes for what a schema sets the width of.
//
// A type's name, a field's and a name in the JSON are as long as a schema
// makes them, so a line that holds one is as wide as it says. rustfmt
// breaks a line wider than `WIDTH`, and each of these is how it
// breaks one, so that it finds nothing to change in a file a generator
// writes.
//
// Each is the layout of rustfmt's defaults in the 2024 edition. A width is
// counted in characters, which is what rustfmt counts for every character
// a terminal shows one column wide.

import { width } from './layout.ts';

/** The columns rustfmt keeps a line within. */
export const WIDTH = 100;

/**
 * The columns a tuple's elements may take on one line: rustfmt writes a
 * wider tuple with an element to a line, though the line has room.
 */
export const TUPLE = 60;

/**
 * The columns a `derive` may take on one line: rustfmt keeps four of a
 * line's columns free of one.
 */
export const DERIVE = 96;

/** The columns a level is indented by. */
const STEP = 4;

/** A Rust type, as the parts rustfmt breaks it between. */
export type Type =
    | { readonly kind: 'name'; readonly name: string }
    | { readonly kind: 'generic'; readonly head: string; readonly parts: readonly Type[] }
    | { readonly kind: 'tuple'; readonly parts: readonly Type[] };

/** The type of `name`, which has no argument. */
export function named(name: string): Type {
    return { kind: 'name', name };
}

/** The type `head` of the arguments `parts`, of which it has one at least. */
export function generic(head: string, parts: readonly Type[]): Type {
    return { kind: 'generic', head, parts };
}

/** A tuple of the elements `parts`, of which it has one at least. */
export function tuple(parts: readonly Type[]): Type {
    return { kind: 'tuple', parts };
}

/** `type`, or nothing. */
export function option(type: Type): Type {
    return generic('::std::option::Option', [type]);
}

/** `types` on one line, a comma between each two. */
function joined(types: readonly Type[]): string {
    return types.map(flat).join(', ');
}

/** `type` on one line. */
export function flat(type: Type): string {
    switch (type.kind) {
        case 'name':
            return type.name;
        case 'generic':
            return `${type.head}<${joined(type.parts)}>`;
        case 'tuple':
            // A tuple of one element is told from that element in brackets
            // by its comma.
            return type.parts.length === 1 ? `(${joined(type.parts)},)` : `(${joined(type.parts)})`;
    }
}

/**
 * The parts rustfmt writes one to a line where it breaks `type`: none where
 * it is a name.
 */
function partsOf(type: Type): readonly Type[] {
    return type.kind === 'name' ? [] : type.parts;
}

/** Whether no tuple in `type` is wider than rustfmt writes one on a line. */
function tight(type: Type): boolean {
    const wide =
        type.kind === 'tuple' && type.parts.length > 1 && width(joined(type.parts)) > TUPLE;
    return !wide && partsOf(type).every(tight);
}

/** `count` spaces. */
function spaces(count: number): string {
    return ' '.repeat(count);
}

/** `lines`, the first of them after `lead`. */
function led(lead: string, lines: readonly string[]): string[] {
    return lines.map((line, at) => (at === 0 ? `${lead}${line}` : line));
}

/** `lines`, the first of them indented a level: each other is indented already. */
function indented(lines: readonly string[]): string[] {
    return led(spaces(STEP), lines);
}

/**
 * What an attribute is on, which says how wide rustfmt lets it be: a type
 * or a variant of an enum, or a field of a struct, whose attribute rustfmt
 * keeps a column free after.
 */
export type Attributed = 'item' | 'field';

/** How rustfmt lays out what is indented by a number of levels. */
export class Layout {
    /** The columns the first line of it is indented by. */
    readonly #depth: number;

    /** The layout of what is `levels` deep. */
    constructor(levels: number) {
        this.#depth = levels * STEP;
    }

    /**
     * The lines of `type` and `suffix` after it. The first starts at the
     * column `offset`, and is written without what leads it there; each
     * other is indented by `indent` and more, on top of the layout's own.
     */
    #lines(type: Type, indent: number, offset: number, suffix: string): string[] {
        const whole = flat(type);
        const fits = offset + width(whole) + width(suffix) <= WIDTH;
        if ((fits && tight(type)) || partsOf(type).length === 0) {
            return [`${whole}${suffix}`];
        }
        let opened = type.kind === 'generic' ? `${type.head}<` : '(';
        let closed = type.kind === 'generic' ? '>' : ')';
        // A tuple that is all a type holds opens on that type's line and
        // closes on its last, and a tuple of one element takes its comma
        // there.
        let within = type;
        for (;;) {
            const [only, ...others] = partsOf(within);
            if (only?.kind !== 'tuple' || others.length > 0) {
                break;
            }
            closed = `)${within.kind === 'tuple' ? ',' : ''}${closed}`;
            opened += '(';
            within = only;
        }
        const deeper = indent + STEP;
        const lines = [opened];
        for (const part of partsOf(within)) {
            lines.push(
                ...led(spaces(deeper), this.#lines(part, deeper, this.#depth + deeper, ',')),
            );
        }
        lines.push(`${spaces(indent)}${closed}${suffix}`);
        return lines;
    }

    /**
     * Whether each of `lines` is within the width, the first of them
     * starting at the column `offset`.
     */
    #fits(lines: readonly string[], offset: number): boolean {
        return lines.every((line, at) => (at === 0 ? offset : this.#depth) + width(line) <= WIDTH);
    }

    /**
     * `lead`, which ends in a `:` or a `=`, then `type` and `suffix`: a
     * field, or a type alias.
     *
     * rustfmt writes the type after `lead` where it fits there. Where it
     * does not, the type is written whole on the line below where it fits
     * that, and broken after `lead` where it does not: below `lead` only
     * where `lead` leaves no room to open it. A type no layout brings
     * within the width is left on its line, as rustfmt leaves it.
     */
    assigned(lead: string, type: Type, suffix: string): string[] {
        const after = this.#depth + width(lead) + 1;
        const beside = this.#lines(type, 0, after, suffix);
        const besideFits = this.#fits(beside, after);
        if (beside.length === 1 && besideFits) {
            return led(`${lead} `, beside);
        }
        const under = this.#depth + STEP;
        const below = this.#lines(type, STEP, under, suffix);
        if (this.#fits(below, under) && (!besideFits || below.length === 1)) {
            return [lead, ...indented(below)];
        }
        if (besideFits) {
            return led(`${lead} `, beside);
        }
        return [`${lead} ${flat(type)}${suffix}`];
    }

    /**
     * The variant `name` of an enum, which holds `type`.
     *
     * rustfmt writes what a variant holds on the line below its name where
     * the variant is too wide for a line, and leaves a variant no layout
     * brings within the width as it is.
     */
    variant(name: string, type: Type): string[] {
        const whole = `${name}(${flat(type)}),`;
        if (this.#depth + width(whole) <= WIDTH && tight(type)) {
            return [whole];
        }
        const under = this.#depth + STEP;
        const lines = [`${name}(`, ...indented(this.#lines(type, STEP, under, ',')), '),'];
        return this.#fits(lines, this.#depth) ? lines : [whole];
    }

    /**
     * The struct `name` of the one field `type`, which has no name.
     *
     * rustfmt writes the field on a line of its own where the struct is too
     * wide for one, a column wider than any other line may be, and two
     * spaces after its `pub` where the type is broken. A struct no layout
     * brings within the width is left as it is.
     */
    wrapped(name: string, type: Type): string[] {
        const whole = `pub struct ${name}(pub ${flat(type)});`;
        if (this.#depth + width(whole) <= WIDTH && tight(type)) {
            return [whole];
        }
        const under = this.#depth + STEP;
        const opened = `pub struct ${name}(`;
        const field = 'pub ';
        // The one line the field may be: a column wider than the width. A
        // type broken there is broken the same after two spaces, since the
        // column it starts at says only whether it is broken.
        const roomy = under + width(field) - 1;
        const held = this.#lines(type, STEP, roomy, ',');
        if (held.length === 1) {
            return this.#fits(held, roomy)
                ? [opened, ...led(`${spaces(STEP)}${field}`, held), ');']
                : [whole];
        }
        const lines = [opened, ...led(`${spaces(STEP)}${field} `, held), ');'];
        return this.#fits(lines, this.#depth) ? lines : [whole];
    }

    /**
     * The attribute `#[serde(said)]`, on what is of `kind`.
     *
     * rustfmt writes what an attribute too wide for a line says on a line
     * of its own, whether or not it fits there.
     */
    attribute(said: string, kind: Attributed): string[] {
        const whole = `#[serde(${said})]`;
        const most = kind === 'item' ? WIDTH : WIDTH - 1;
        if (this.#depth + width(whole) <= most) {
            return [whole];
        }
        return ['#[serde(', `${spaces(STEP)}${said}`, ')]'];
    }
}

/**
 * A `derive` of `traits`: on one line where it is no wider than
 * {@link DERIVE}, the traits on a line of their own where they fit one, and
 * one to a line where they do not. The comma after the traits on a line of
 * their own is a column rustfmt does not count.
 */
export function derive(traits: readonly string[]): string[] {
    const together = traits.join(', ');
    const whole = `#[derive(${together})]`;
    if (width(whole) <= DERIVE) {
        return [whole];
    }
    if (STEP + width(together) <= WIDTH) {
        return ['#[derive(', `${spaces(STEP)}${together},`, ')]'];
    }
    return ['#[derive(', ...traits.map((name) => `${spaces(STEP)}${name},`), ')]'];
}

/**
 * The parts of a name that are compared one by one: each run of digits, and
 * each other character.
 */
const PARTS = /\d+|\D/gu;

/** `one` against `other`, each a number or a text, as a sort is answered. */
function ordered<T extends number | string>(one: T, other: T): number {
    return Number(one > other) - Number(one < other);
}

/**
 * The order rustfmt puts two modules in where each is the path of a `use`.
 *
 * It reads a run of digits as the number it writes, so that `a2` is before
 * `a10`, and of two runs of one number the one with more zeros before it is
 * first. A `_` is before every other character, a name is after each name
 * it begins with, and any other two characters are in the order of their
 * bytes. A module's name is of ASCII, so its bytes are its characters.
 */
export function version(one: string, other: string): number {
    const parts = one.match(PARTS) ?? [];
    const otherParts = other.match(PARTS) ?? [];
    let zeros = 0;
    // A part is taken from each name at every turn, so the turns are as
    // many as the shorter name has parts.
    for (const [at, part] of parts.entries()) {
        const otherPart = otherParts[at];
        if (otherPart === undefined) {
            return 1;
        }
        const by =
            numbered(part) && numbered(otherPart)
                ? byNumber(part, otherPart)
                : lettered(part, otherPart);
        if (by !== 0) {
            return by;
        }
        // Two parts that are equal and of two lengths are one number, and
        // the first such two decide where nothing else does.
        if (zeros === 0) {
            zeros = ordered(otherPart.length, part.length);
        }
    }
    return otherParts.length > parts.length ? -1 : zeros;
}

/** Whether `part` is a run of digits: a part that is none holds no digit. */
function numbered(part: string): boolean {
    return /\d/u.test(part);
}

/** The order of two runs of digits, each the number it writes. */
function byNumber(run: string, otherRun: string): number {
    const number = run.replace(/^0+/u, '');
    const otherNumber = otherRun.replace(/^0+/u, '');
    return number.length === otherNumber.length
        ? ordered(number, otherNumber)
        : ordered(number.length, otherNumber.length);
}

/**
 * The order of two parts that are not both numbers: `_` first, and the rest
 * as their characters are.
 */
function lettered(one: string, other: string): number {
    if (one === other) {
        return 0;
    }
    if (one === '_') {
        return -1;
    }
    return other === '_' ? 1 : ordered(one, other);
}
