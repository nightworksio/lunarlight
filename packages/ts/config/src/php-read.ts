// The array a PHP file returns, read as PHP reads it with where each part of it is written, as the
// Rust crate's `php` module reads it. The file is PHP from its `<?php` on, and its first `return`
// outside any bracket returns the array. An element's key is a string, an integer, or nothing,
// which PHP numbers one past the highest integer key before it, as PHP 8.3 does; a key PHP works
// out when it runs names nothing, and neither do the elements after it with none. Arrays are read
// on a stack of their own, at most `PHP_MOST_DEPTH` deep.

import { lower } from '@nightworksio/lunarlight-shared';

import { type Quote, said } from './php-literal.ts';
import { deepest, type Ended, Refusal, Scan } from './php-scan.ts';

/** @internal An array, `[…]` or `array(…)`: where it is, where it opens, its form and its elements. */
export interface PhpArray {
    readonly start: number;
    end: number;
    readonly open: number;
    readonly long: boolean;
    readonly items: Item[];
}

/** @internal An element: where it is, its key and its `=>` where written, the key PHP reads, its value. */
export interface Item {
    readonly start: number;
    readonly end: number;
    readonly key: { readonly start: number; readonly end: number } | undefined;
    readonly arrow: number | undefined;
    readonly name: string | undefined;
    readonly value: Node;
}

/** @internal What an element holds: a string that says a text, an array, or a kept expression. */
export type Node =
    | {
          readonly kind: 'text';
          readonly start: number;
          readonly end: number;
          readonly quote: Quote;
          readonly said: string;
      }
    | { readonly kind: 'array'; readonly array: PhpArray }
    | { readonly kind: 'kept'; readonly start: number; readonly end: number };

/** @internal Where `node` is written. */
export function nodeAt(node: Node): { start: number; end: number } {
    return node.kind === 'array' ? { start: node.array.start, end: node.array.end } : node;
}

/** @internal The element of `array` PHP reads for `name`, the last that has it, and its index. */
export function itemOf(array: PhpArray, name: string): [number, Item] | undefined {
    for (const [index, item] of [...array.items.entries()].reverse()) {
        if (item.name === name) {
            return [index, item];
        }
    }
    return undefined;
}

/** @internal The closing bracket of `array`. */
export function closeOf(array: PhpArray): number {
    return array.end - 1;
}

/** @internal The number a key is, where PHP reads it as one: `"7"` and `7` are one key, `"07"` another. */
export function integer(name: string): bigint | undefined {
    if (!/^-?\d+$/u.test(name)) {
        return undefined;
    }
    const number = BigInt(name);
    const fits = number >= -(2n ** 63n) && number < 2n ** 63n;
    return fits && number.toString() === name ? number : undefined;
}

/** A key: where it is written, where its `=>` is, and what PHP reads it as, if it is known. */
interface Key {
    readonly start: number;
    readonly end: number;
    readonly arrow: number;
    readonly name: string | undefined;
}

/** @internal The keys PHP gives an array's elements that have none. */
export class Numbers {
    /** One past the highest integer key so far. */
    #next: bigint | undefined = undefined;
    /** Whether a key PHP works out when it runs came before, which may be any integer. */
    #unknown = false;

    /**
     * The key PHP gives the next element written with none: one past the highest integer key, `0`
     * where there is none, and nothing known after a key PHP works out when it runs.
     */
    given(): string | undefined {
        if (this.#unknown) {
            return undefined;
        }
        const next = this.#next ?? 0n;
        return next < 2n ** 63n ? next.toString() : undefined;
    }

    /** Counts an element PHP reads by `name`, `undefined` where it works the name out when it runs. */
    take(name: string | undefined): void {
        const number = name === undefined ? undefined : integer(name);
        if (name === undefined) {
            this.#unknown = true;
        } else if (number !== undefined && (this.#next === undefined || number >= this.#next)) {
            this.#next = number + 1n;
        }
    }
}

/** An array being read, the keys PHP gives its elements with none, and whether one may come next. */
class Open {
    readonly array: PhpArray;
    readonly numbers = new Numbers();
    ready = true;

    constructor(start: number, open: number, long: boolean) {
        this.array = { start, end: start, open, long, items: [] };
    }

    closer(): string {
        return this.array.long ? ')' : ']';
    }

    /** Adds the element at `start` with `key` and `value`, ending at `end`, with the key PHP gives it. */
    push(start: number, key: Key | undefined, value: Node, end: number): void {
        const name = key === undefined ? this.numbers.given() : key.name;
        this.numbers.take(name);
        this.array.items.push({
            start,
            end,
            key: key === undefined ? undefined : { start: key.start, end: key.end },
            arrow: key?.arrow,
            name,
            value,
        });
    }
}

/** @internal The array `text` returns. */
export function readArray(text: string): PhpArray {
    const scan = new Scan(text);
    const small = lower(text);
    const tag = small.indexOf('<?php');
    if (tag < 0) {
        throw new Refusal('php_no_array', 0);
    }
    let at = tag + 5;
    let depth = 0;
    for (;;) {
        at = scan.space(at);
        const character = text[at];
        if (character === undefined || scan.starts(at, '?>')) {
            throw new Refusal('php_no_array', at);
        }
        const end = scan.token(at);
        // `$return` and `->return` are names of PHP's own, and no statement.
        const before = text[at - 1];
        const own = before === '$' || before === '>' || before === ':';
        if (depth === 0 && !own && small.slice(at, end) === 'return') {
            return returned(scan, end);
        }
        depth = deeper(depth, character, at);
        at = end;
    }
}

/** The array the `return` that ends at `end` returns, which a `;` or the end of the PHP ends. */
function returned(scan: Scan, end: number): PhpArray {
    const value = scan.space(end);
    const opened = opening(scan, value);
    if (opened === undefined) {
        throw new Refusal('php_no_array', value);
    }
    const array = readFrom(scan, value, opened[0], opened[1]);
    const after = scan.space(array.end);
    if (scan.text[after] === ';' || scan.starts(after, '?>')) {
        return array;
    }
    throw new Refusal('php_no_array', value);
}

/** How many brackets are open after `character` at `at`, from `depth`; PHP refuses one that closes none. */
function deeper(depth: number, character: string, at: number): number {
    if ('([{'.includes(character)) {
        return depth + 1;
    }
    if (!')]}'.includes(character)) {
        return depth;
    }
    if (depth === 0) {
        throw new Refusal('php', at);
    }
    return depth - 1;
}

/** Where the array at `at` opens, after its bracket, and whether it is `array(…)`; nothing for none. */
function opening(scan: Scan, at: number): [number, boolean] | undefined {
    if (scan.text[at] === '[') {
        return [at + 1, false];
    }
    const end = scan.name(at);
    if (lower(scan.text.slice(at, end)) !== 'array') {
        return undefined;
    }
    const bracket = scan.space(end);
    return scan.text[bracket] === '(' ? [bracket + 1, true] : undefined;
}

/** The array that starts at `at` and opens at `open`, and every array in it, on a stack of its own. */
function readFrom(scan: Scan, at: number, open: number, long: boolean): PhpArray {
    let top = new Open(at, open, long);
    const within: [Open, number, Key | undefined][] = [];
    let next = open;
    for (;;) {
        next = scan.space(next);
        const character = scan.text[next];
        if (character === top.closer()) {
            top.array.end = next + 1;
            const outer = within.pop();
            if (outer === undefined) {
                return top.array;
            }
            const done = top.array;
            top = outer[0];
            next = closed(scan, top, done, outer[1], outer[2]);
            continue;
        }
        if (character === undefined) {
            throw new Refusal('php', top.array.start);
        }
        // A comma parts two elements. Anything else where one ended, a `;` or a bracket that closes
        // none, starts an element that is nothing, which is refused where it is added.
        if (!top.ready && character === ',') {
            next += 1;
            top.ready = true;
            continue;
        }
        top.ready = false;
        const start = next;
        // An array is no key, so one that starts an element is its value.
        const [key, value] =
            opening(scan, start) === undefined ? keyed(scan, start) : [undefined, start];
        const opened = opening(scan, value);
        if (opened !== undefined) {
            // The arrays open are those within, the one on top and this one.
            deepest(within.length + 2, value);
            within.push([top, start, key]);
            top = new Open(value, opened[0], opened[1]);
            next = opened[0];
            continue;
        }
        next = added(scan, top, start, key, value);
    }
}

/** Adds to `top` the element at `start` with `key` and the value at `value`, which is no array, and says where what is after it is. */
function added(scan: Scan, top: Open, start: number, key: Key | undefined, value: number): number {
    const [node, ended] = leaf(scan, value);
    // PHP has no element that is nothing, `[, 'a']`.
    if (ended.end === value) {
        throw new Refusal('php', value);
    }
    top.push(start, key, node, ended.end);
    return ended.next;
}

/** The key of the element at `start`, where it has one, and where its value starts. */
function keyed(scan: Scan, start: number): [Key | undefined, number] {
    // The `=>` of an arrow function is the function's.
    if (arrowFunction(scan, start)) {
        return [undefined, start];
    }
    const first = scan.expression(start, 'arrow');
    if (scan.starts(start, '...')) {
        // A spread has no key PHP gives before it runs.
        return [{ start, end: start, arrow: start, name: undefined }, start];
    }
    if (!scan.starts(first.next, '=>')) {
        return [undefined, start];
    }
    if (first.end === start) {
        throw new Refusal('php', start);
    }
    const key = { start, end: first.end, arrow: first.next, name: keyName(scan, start, first.end) };
    return [key, scan.space(first.next + 2)];
}

/** Whether an arrow function starts at `at`: `fn` or `static fn`, after the attributes, `#[Pure]`, before it. */
function arrowFunction(scan: Scan, at: number): boolean {
    let start = at;
    // An attribute that is not closed is refused where the element is read, as anything is.
    while (scan.starts(start, '#[')) {
        let ended = scan.expression(start + 2, 'value');
        while (scan.text[ended.next] === ',') {
            ended = scan.expression(ended.next + 1, 'value');
        }
        start = scan.space(ended.next + 1);
    }
    const word = (from: number): [string, number] => {
        const end = scan.name(from);
        return [lower(scan.text.slice(from, end)), end];
    };
    const [first, end] = word(start);
    const named = first === 'static' ? word(scan.space(end))[0] : first;
    // `fn` is a word of PHP's own, which names nothing else.
    return named === 'fn';
}

/**
 * Adds `done`, an array that was the value of the element at `start` of `top` with `key`, and says
 * where what is after it is. An array that is a part of an expression makes the element's value that
 * expression, which is kept; one that is a part of what is before a `=>` makes it a key PHP works
 * out, whose value is read as any other but an array, which is kept.
 */
function closed(
    scan: Scan,
    top: Open,
    done: PhpArray,
    start: number,
    key: Key | undefined,
): number {
    const after = scan.space(done.end);
    const next = scan.text[after];
    if (next === ',' || next === top.closer()) {
        top.push(start, key, { kind: 'array', array: done }, done.end);
        return after;
    }
    if (key === undefined) {
        const first = scan.expression(start, 'arrow');
        if (scan.starts(first.next, '=>')) {
            const value = scan.space(first.next + 2);
            const [node, ended] = leaf(scan, value);
            const unknown = { start, end: first.end, arrow: first.next, name: undefined };
            top.push(start, unknown, node, ended.end);
            return ended.next;
        }
    }
    const ended = scan.expression(done.start, 'value');
    top.push(start, key, { kind: 'kept', start: done.start, end: ended.end }, ended.end);
    return ended.next;
}

/** The value at `value` that is no array, and where it ends: a string that says a text, or kept. */
function leaf(scan: Scan, value: number): [Node, Ended] {
    const ended = scan.expression(value, 'value');
    // An expression of more than one token is no string: what is between two has a quote.
    const read = said(scan.text.slice(value, ended.end));
    const node: Node =
        read === undefined
            ? { kind: 'kept', start: value, end: ended.end }
            : { kind: 'text', start: value, end: ended.end, quote: read.quote, said: read.said };
    return [node, ended];
}

/** The bases an integer key is written in besides decimal: each its prefix and its digits. */
const RADIXES: readonly (readonly [number, string, RegExp])[] = [
    [16, '0x', /^[0-9a-f]+$/u],
    [2, '0b', /^[01]+$/u],
    [8, '0o', /^[0-7]+$/u],
    // A legacy octal, `017`.
    [8, '0', /^[0-7]+$/u],
];

/**
 * The key written from `start` to `end`, as PHP reads it: what a string says, or an integer, `-`
 * before one among them, in decimal; nothing for anything else, which PHP works out when it runs.
 */
function keyName(scan: Scan, start: number, end: number): string | undefined {
    const written = scan.text.slice(start, end);
    const read = said(written);
    // A string read whole is the one token of the key.
    if (read !== undefined) {
        return read.said;
    }
    const negative = written.startsWith('-');
    const digits = scan.text.slice(negative ? scan.space(start + 1) : start, end);
    // A name that starts with `_` is a constant's, though the `_` between digits is read past.
    if (!/^\d/u.test(digits)) {
        return undefined;
    }
    const small = lower(digits.replaceAll('_', ''));
    const [radix, prefix, allowed] = RADIXES.find(
        ([, prefix]) => small.length > prefix.length && small.startsWith(prefix),
    ) ?? [10, '', /^\d+$/u];
    const body = small.slice(prefix.length);
    if (!allowed.test(body)) {
        return undefined;
    }
    // Read a digit at a time, and only as far as 64 bits reach, so a long run of them costs no more
    // than its length.
    let magnitude = 0n;
    for (const digit of body) {
        magnitude = magnitude * BigInt(radix) + BigInt(Number.parseInt(digit, radix));
        if (magnitude > 2n ** 63n) {
            return undefined;
        }
    }
    const number = negative ? -magnitude : magnitude;
    return number < 2n ** 63n ? number.toString() : undefined;
}
