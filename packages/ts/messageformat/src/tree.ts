// A message that was read, and that has nothing wrong with it.
//
// The tree is that of MF2, with one addition: a pattern may choose between variants anywhere in
// it, because one of MF1 does. What MF1 asks for is written as the functions of MF2 that do it, and
// what has no such function is in the namespace `icu`.
import { MessageError } from './error.ts';
import { parseMf1 } from './mf1.ts';
import { parseMf2 } from './mf2.ts';
import { Starts } from './place.ts';
import { valid } from './valid.ts';

/** Text, as it is, without what its syntax makes one write around it. */
export interface Text {
    readonly type: 'text';
    readonly text: string;
    readonly start: number;
    readonly end: number;
}

/** A value: text that is written in the message, or a variable, without its `$`. */
export interface Operand {
    readonly value: string;
    readonly variable: boolean;
}

/** An option of a function or of a markup. */
export interface Setting {
    readonly name: string;
    readonly value: Operand;
    readonly start: number;
    readonly end: number;
}

/** Something said for people and tools, such as `@translate=no`, which changes nothing. */
export interface Attribute {
    readonly name: string;
    readonly value: string | undefined;
}

/** What is done to a value: a function, by its name without its `:`, and how. */
export interface Annotation {
    readonly name: string;
    readonly options: readonly Setting[];
}

/** A value, and what is done to it. */
export interface Expression {
    readonly type: 'expression';
    readonly operand: Operand | undefined;
    readonly function: Annotation | undefined;
    readonly attributes: readonly Attribute[];
    readonly start: number;
    readonly end: number;
}

/** A mark in the text, such as where a link starts. */
export interface Markup {
    readonly type: 'markup';
    readonly kind: 'open' | 'close' | 'standalone';
    readonly name: string;
    readonly options: readonly Setting[];
    readonly attributes: readonly Attribute[];
    readonly start: number;
    readonly end: number;
}

/** A pattern, and the values it is for. */
export interface Variant {
    /** One for each selector: the value it is for, or nothing for every value (`*`, or the `other` of MF1). */
    readonly keys: readonly (string | undefined)[];
    readonly pattern: Pattern;
    readonly start: number;
    readonly end: number;
}

/** One of several patterns, by the value of something. In MF2 it is the whole message. */
export interface Select {
    readonly type: 'select';
    readonly selectors: readonly Expression[];
    readonly variants: readonly Variant[];
    readonly start: number;
    readonly end: number;
}

export type Part = Text | Expression | Markup | Select;
export type Pattern = readonly Part[];

/** A variable that is given a meaning: `.input` and `.local`. An `.input` is about the value of its own name. */
export interface Declaration {
    readonly name: string;
    readonly value: Expression;
    readonly input: boolean;
    readonly start: number;
    readonly end: number;
}

export interface Tree {
    readonly mf2: boolean;
    readonly declarations: readonly Declaration[];
    readonly pattern: Pattern;
    /** Where its lines start, for the place of what is wrong when it is written. */
    readonly starts: Starts;
}

/** The longest message that is read, in bytes. */
export const MOST_BYTES = 65_536;

/**
 * Reads a message, in MF2 or else MF1: the message, or everything that is wrong with it, in the
 * order it is written. Reading goes on after an error, and what the whole message means is only
 * looked at when all of it could be read.
 */
export function parseTree(bytes: Uint8Array, mf2: boolean): Tree | MessageError[] {
    if (bytes.length > MOST_BYTES) {
        return [tooLong(bytes.length)];
    }
    const starts = Starts.of(bytes);
    const [declarations, pattern, errors] = mf2
        ? parseMf2(bytes, starts)
        : [[], ...parseMf1(bytes, starts)];
    if (errors.length > 0) {
        return errors;
    }
    const invalid = valid(declarations, pattern, starts);
    return invalid.length === 0 ? { mf2, declarations, pattern, starts } : invalid;
}

/** The same expression, at another place. */
export function moved(expression: Expression, start: number, end: number): Expression {
    return { ...expression, start, end };
}

/** The first byte is on the first line, so the lines of a text too long to read are not counted. */
function tooLong(length: number): MessageError {
    return new MessageError('too_long', Starts.NONE.place(0), length);
}
