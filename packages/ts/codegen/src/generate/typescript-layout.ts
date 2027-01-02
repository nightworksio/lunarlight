// The lines Prettier writes for what a schema sets the width of.
//
// A type's name, a member's and a word of a set are as long as a schema
// makes them, so a line that holds one is as wide as it says. Prettier
// breaks a line wider than `WIDTH`, and this is how it breaks one, so
// that it finds nothing to change in a file a generator writes.
//
// It is the layout of Prettier's defaults. A type nested deeper than a
// schema's types commonly are is laid out by rules this does not hold, so a
// line of one that is too wide is written under `IGNORE`, which tells
// Prettier to leave it.

import { characters, cut, lower } from '@nightworksio/lunarlight-shared';

/** The columns Prettier keeps a line within. */
export const WIDTH = 80;

/** The columns a level is indented by. */
const STEP = 2;

/** The comment that tells Prettier to leave what follows as it is. */
export const IGNORE = '// prettier-ignore';

/**
 * A TypeScript type, as the parts Prettier breaks it between: a name, a
 * keyword or a literal, written whole; one of the types, of which it has
 * two at least; an object of any key, each value of the type; an array of
 * the type; an array of an element for each of the types; or a secret of the
 * type.
 */
export type Type =
    | { readonly kind: 'atom'; readonly text: string }
    | { readonly kind: 'union'; readonly members: readonly Type[] }
    | { readonly kind: 'map'; readonly value: Type }
    | { readonly kind: 'list'; readonly item: Type }
    | { readonly kind: 'tuple'; readonly elements: readonly Type[] }
    | { readonly kind: 'secret'; readonly head: string; readonly inner: Type };

/** The type written as `text`. */
export function atom(text: string): Type {
    return { kind: 'atom', text };
}

/**
 * One of `members`: the members of each that is a union itself, since one
 * within another is written as one, and the member alone where there is
 * one.
 */
export function union(members: readonly Type[]): Type {
    const all = members.flatMap((member) => (member.kind === 'union' ? member.members : [member]));
    const [only, ...others] = all;
    return only !== undefined && others.length === 0 ? only : { kind: 'union', members: all };
}

/** `type` on one line. */
export function flat(type: Type): string {
    switch (type.kind) {
        case 'atom':
            return type.text;
        case 'union':
            return type.members.map(flat).join(' | ');
        case 'map':
            return `{ [key: string]: ${flat(type.value)} }`;
        case 'list':
            // A union is bracketed, so that the array is of it and not of
            // its last member; Prettier takes the brackets off any other.
            return type.item.kind === 'union' ? `(${flat(type.item)})[]` : `${flat(type.item)}[]`;
        case 'tuple':
            return `[${type.elements.map(flat).join(', ')}]`;
        case 'secret':
            return `${type.head}<${flat(type.inner)}>`;
    }
}

/** Whether `type` is written whole, as a secret of a type is that is written whole itself. */
function whole(type: Type): boolean {
    return type.kind === 'secret' ? whole(type.inner) : type.kind === 'atom';
}

/**
 * Whether `type` is written whole, or is an array of one that is: what
 * Prettier never breaks.
 */
function simple(type: Type): boolean {
    return whole(type.kind === 'list' ? type.item : type);
}

/**
 * Whether a union holds `type` on a line: it is simple, or an object or a
 * tuple of what is.
 */
function inline(type: Type): boolean {
    switch (type.kind) {
        case 'map':
            return simple(type.value);
        case 'tuple':
            return type.elements.every(simple);
        default:
            return simple(type);
    }
}

/** Whether `type` is `null`. */
function isNull(type: Type): boolean {
    return type.kind === 'atom' && type.text === 'null';
}

/** `line`, a level deeper. */
function deeper(line: string): string {
    return `${' '.repeat(STEP)}${line}`;
}

/**
 * What a line is of, which says where Prettier breaks one too wide to
 * break within: a type alias, whose type Prettier writes on the line
 * below; a member of an interface, which Prettier leaves on its line; a
 * member of any key, whose brackets Prettier breaks within where it breaks
 * nothing else, by a rule this does not hold; or a member whose name is
 * written in brackets, which no layout is held for where it is too wide.
 */
export type Stated = 'alias' | 'member' | 'index' | 'computed';

/**
 * `lead`, which ends in a `=` or a `:`, then `type` and a `;`, written
 * `levels` deep: a type alias, or a member of an interface.
 *
 * Where Prettier's layout of it is not one of those this holds, the line is
 * written whole under {@link IGNORE}.
 */
export function statement(lead: string, type: Type, levels: number, stated: Stated): string[] {
    return lines(lead, type, levels * STEP, stated) ?? ignored(`${lead} ${flat(type)};`);
}

/**
 * A JSON number as Prettier writes the literal: in lower case, with no `+` and
 * no zeros before its exponent and no exponent of nothing, and with no zeros
 * after its fraction but the one a fraction of nothing keeps. So `2.50` is
 * `2.5`, `1E+05` is `1e5`, `3e00` is `3`, and `1.0` and `100` are as they are.
 */
export function number(written: string): string {
    const small = lower(written);
    const [mantissa, exponent] = cut(small, 'e') ?? [small, ''];
    const [whole, fraction] = cut(mantissa, '.') ?? [mantissa, undefined];
    const said = fraction === undefined ? whole : `${whole}.${trimmed(fraction)}`;
    // A whole number of any length, read with its sign and without the zeros before it. No
    // exponent reads as one of nothing.
    const power = BigInt(exponent);
    return power === 0n ? said : `${said}e${String(power)}`;
}

/** `fraction` without the zeros it ends with, but the one a fraction of nothing keeps. */
function trimmed(fraction: string): string {
    let end = fraction.length;
    // Before the first character there is none, which is no zero.
    while (fraction[end - 1] === '0') {
        end -= 1;
    }
    return end === 0 ? '0' : fraction.slice(0, end);
}

/** `line` as Prettier is told to leave it. */
export function ignored(line: string): string[] {
    return [IGNORE, line];
}

/**
 * `lead`, then `held` and a `;`, where `held` is a union that fits a line
 * of its own: on one line where the two fit it, and on two where they do
 * not.
 */
export function either(lead: string, held: string): string[] {
    const one = `${lead} ${held};`;
    return characters(one) <= WIDTH ? [one] : [lead, deeper(`${held};`)];
}

/** `member` as one of a union written a member to a line, then `suffix`. */
function barred(member: Type, suffix: string): string {
    return deeper(`| ${flat(member)}${suffix}`);
}

/**
 * `lead` and an object of any key, each value of `value`, written over
 * lines and closed by `closed`.
 */
function braced(lead: string, value: Type, indent: number, closed: string): string[] | undefined {
    const inner = lines('[key: string]:', value, indent + STEP, 'index');
    return inner === undefined ? undefined : [`${lead} {`, ...inner.map(deeper), closed];
}

/**
 * The lines of `lead`, `type` and a `;`, the first of them indented by
 * `indent` columns, which no line has: nothing where the layout is not one
 * of those this holds.
 */
function lines(lead: string, type: Type, indent: number, stated: Stated): string[] | undefined {
    const one = `${lead} ${flat(type)};`;
    if (indent + characters(one) <= WIDTH) {
        return [one];
    }
    if (stated === 'computed') {
        return undefined;
    }
    const below = deeper(`${flat(type)};`);
    // What Prettier does not break within goes below an alias's `=`, and
    // stays after a member's `:`.
    const unbroken = { alias: [lead, below], member: [one], index: undefined }[stated];
    switch (type.kind) {
        case 'atom':
            return unbroken;
        case 'secret':
            return whole(type) ? unbroken : undefined;
        case 'map':
            return braced(lead, type.value, indent, '};');
        case 'list':
            return listed(lead, type.item, indent, unbroken);
        case 'tuple':
            return tupled(lead, type.elements);
        case 'union':
            return united(lead, type.members, indent, unbroken, below);
    }
}

/**
 * The lines of `lead` and an array of `item`, which is broken where its
 * item is a union of types written whole: within brackets, on one line
 * where it fits one and a member to a line where it does not.
 */
function listed(
    lead: string,
    item: Type,
    indent: number,
    unbroken: string[] | undefined,
): string[] | undefined {
    if (whole(item)) {
        return unbroken;
    }
    if (item.kind !== 'union' || !item.members.every(whole)) {
        return undefined;
    }
    const inner = deeper(flat(item));
    const within =
        indent + characters(inner) <= WIDTH
            ? [inner]
            : item.members.map((member) => barred(member, ''));
    return [`${lead} (`, ...within, ')[];'];
}

/**
 * Whether Prettier breaks nowhere within `type`: it is simple, or is one type
 * written whole and `null`, which Prettier keeps on a line however wide the
 * two are.
 */
function unbreakable(type: Type): boolean {
    if (type.kind !== 'union') {
        return simple(type);
    }
    const [only, ...others] = type.members.filter((member) => !isNull(member));
    return only !== undefined && whole(only) && others.length === 0;
}

/**
 * The lines of `lead` and an array of `elements`, an element to a line, where
 * Prettier breaks within none of them.
 */
function tupled(lead: string, elements: readonly Type[]): string[] | undefined {
    if (!elements.every(unbreakable)) {
        return undefined;
    }
    return [`${lead} [`, ...elements.map((element) => deeper(`${flat(element)},`)), '];'];
}

/**
 * The lines of `lead` and one of `members`, which `below` holds on one
 * line: below the lead where that line fits, and a member to a line where
 * it does not.
 */
function united(
    lead: string,
    members: readonly Type[],
    indent: number,
    unbroken: string[] | undefined,
    below: string,
): string[] | undefined {
    // A type or `null` is kept together, as Prettier keeps it: an object
    // opens on the line and closes before the `null`, and what is written
    // whole is not broken from it.
    const [first, second, ...others] = members;
    if (first?.kind === 'map' && second !== undefined && isNull(second) && others.length === 0) {
        return braced(lead, first.value, indent, '} | null;');
    }
    const [only, ...rest] = members.filter((member) => !isNull(member));
    if (only !== undefined && rest.length === 0) {
        if (whole(only)) {
            return unbroken;
        }
        if (!simple(only)) {
            return undefined;
        }
    }
    if (!members.every(inline)) {
        return undefined;
    }
    if (indent + characters(below) <= WIDTH) {
        return [lead, below];
    }
    const last = members.length - 1;
    const each = members.map((member, at) => barred(member, at === last ? ';' : ''));
    // A member too wide for its line is broken within, which is nothing
    // where every member is simple.
    const wide = each.some((line) => indent + characters(line) > WIDTH);
    return wide && !members.every(simple) ? undefined : [lead, ...each];
}
