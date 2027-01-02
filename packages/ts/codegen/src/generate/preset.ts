// What a field that is left out is, where its schema's `default` says so and its type can hold it, as
// the Rust crate reads one.

import type { Constant, Preset } from '@nightworksio/lunarlight-schema';

import { type Item, type Member, namesItself, type Planned, whole, type Word } from './plan.ts';
import type { Width } from './width.ts';

/** What a field is where it is left out, as each language writes it. */
export type Given =
    | { readonly kind: 'null' }
    | { readonly kind: 'boolean'; readonly value: boolean }
    /** A whole number, as the schema writes it. */
    | { readonly kind: 'integer'; readonly written: string }
    /** Any number, as the schema writes it. */
    | { readonly kind: 'number'; readonly written: string }
    | { readonly kind: 'string'; readonly text: string }
    /** A string of the closed set `set`, which is the type of that name. */
    | { readonly kind: 'word'; readonly set: string; readonly word: Word }
    | { readonly kind: 'list' }
    | { readonly kind: 'map' };

/**
 * What `field` is where it is left out: what its schema's `default` says, where the field may be left
 * out, its type holds that, and each language can write it as a constant. A list or an object that
 * holds something is none of those, nor is a value of a union or of any type. A secret has none, as
 * what it is would stand in the code.
 */
export function given(field: Member): Given | undefined {
    return field.required || field.preset === undefined
        ? undefined
        : held(field.type, field.preset);
}

/** What `preset` is as an `item`, where it is one: what the type it names takes, or a word of it. */
function heldBy(item: Item, preset: Preset): Given | undefined {
    const { body } = item;
    if (body.kind === 'alias') {
        // One that names itself is no alias in every language, and so takes no constant.
        return namesItself(item, body.type) ? undefined : held(body.type, preset);
    }
    const word =
        body.kind === 'words'
            ? body.words.find(({ value }) => value === textOf(preset))
            : undefined;
    return word === undefined ? undefined : { kind: 'word', set: item.name, word };
}

/** What `preset` is as a `planned`, where it is one. */
function held(planned: Planned, preset: Preset): Given | undefined {
    if (planned.kind === 'nullable') {
        return isNull(preset) ? { kind: 'null' } : held(planned.inner, preset);
    }
    if (planned.kind === 'item') {
        return heldBy(planned.item, preset);
    }
    if (planned.kind === 'list' && preset.kind === 'empty_list') {
        return { kind: 'list' };
    }
    if (planned.kind === 'map' && preset.kind === 'empty_map') {
        return { kind: 'map' };
    }
    return preset.kind === 'constant' ? constant(planned, preset.value) : undefined;
}

/** What the constant `value` is as a `planned` of no item, where it is one. */
function constant(planned: Planned, value: Constant): Given | undefined {
    if (planned.kind === 'boolean' && value.kind === 'bool') {
        return { kind: 'boolean', value: value.value };
    }
    if (planned.kind === 'string' && value.kind === 'string') {
        return { kind: 'string', text: value.text };
    }
    if (value.kind !== 'number') {
        return undefined;
    }
    const { written } = value;
    if (planned.kind === 'integer' && whole(written) && fits(written, planned.width)) {
        return { kind: 'integer', written: String(BigInt(written)) };
    }
    // One past what a double holds is none a language writes as it is.
    return planned.kind === 'number' && Number.isFinite(Number(written))
        ? { kind: 'number', written }
        : undefined;
}

/** The least and the most a whole number of a width is, in the 64 bits with a sign PHP has. */
const MOST: Readonly<Record<Width, readonly [bigint, bigint]>> = {
    i8: [-128n, 127n],
    i16: [-32_768n, 32_767n],
    i32: [-2_147_483_648n, 2_147_483_647n],
    // PHP reads the digits of the least one as a number too great, and then its sign.
    i64: [-9_223_372_036_854_775_807n, 9_223_372_036_854_775_807n],
    u8: [0n, 255n],
    u16: [0n, 65_535n],
    u32: [0n, 4_294_967_295n],
    u64: [0n, 9_223_372_036_854_775_807n],
};

/** Whether the whole number `written` is one of `width`, which every language writes. */
function fits(written: string, width: Width): boolean {
    const [least, most] = MOST[width];
    const value = BigInt(written);
    return value >= least && value <= most;
}

/** Whether `preset` is `null`. */
function isNull(preset: Preset): boolean {
    return preset.kind === 'constant' && preset.value.kind === 'null';
}

/** The string `preset` is, where it is one. */
function textOf(preset: Preset): string | undefined {
    return preset.kind === 'constant' && preset.value.kind === 'string'
        ? preset.value.text
        : undefined;
}
