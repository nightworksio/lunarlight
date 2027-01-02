// Each edit of a PHP file, as the text it makes, as the Rust crate's `php` module makes it: the
// characters it is about rewritten, and every other character as it was. A key and a value are
// written as the file writes its own.

import { append, largest } from '@nightworksio/lunarlight-shared';

import { chars, type Layout, type Style } from './php-layout.ts';
import { changed, type Quote, quoted, said } from './php-literal.ts';
import {
    closeOf,
    integer,
    itemOf,
    type Item,
    type Node,
    nodeAt,
    Numbers,
    type PhpArray,
} from './php-read.ts';
import { MOST_DEPTH } from './php-scan.ts';
import { PhpValue } from './php-value.ts';

/** @internal An edit refused for a kind of the path module's, at an index of the text, or for no place. */
export class EditRefusal extends Error {
    readonly reason: 'no_path' | 'mismatch' | 'key_exists' | 'php_expression' | 'too_deep';
    readonly at: number | undefined;
    readonly path: readonly string[];

    constructor(reason: EditRefusal['reason'], at: number | undefined, path: readonly string[]) {
        super(reason);
        this.reason = reason;
        this.at = at;
        this.path = path;
    }
}

/** Characters to put in place of others. */
type Splice = readonly [number, number, string];

/** Where an element is added: on a line of its own, or in place of a range with what is around it. */
type Spot =
    | {
          readonly kind: 'line';
          readonly at: number;
          readonly indent: string;
          readonly comma: boolean;
          readonly missing: number | undefined;
      }
    | {
          readonly kind: 'inline';
          readonly start: number;
          readonly end: number;
          readonly before: string;
          readonly after: string;
      };

/**
 * Where a value is written: its array's form, and whether it is on lines of its own; an array on
 * lines has its element's indentation and its alignment, which one on a line does not use.
 */
type Place =
    | { readonly lined: false; readonly long: boolean }
    | {
          readonly lined: true;
          readonly long: boolean;
          readonly indent: string;
          readonly aligned: boolean;
      };

/** Where a path leads. */
type Walk =
    | { readonly kind: 'root' }
    | {
          readonly kind: 'found';
          readonly array: PhpArray;
          readonly index: number;
          readonly item: Item;
      }
    | {
          readonly kind: 'missing';
          readonly array: PhpArray;
          readonly depth: number;
          readonly step: string;
      }
    | { readonly kind: 'blocked'; readonly item: Item };

/** What `node` holds. @internal */
export function nodeValue(node: Node): PhpValue {
    if (node.kind === 'text') {
        return PhpValue.text(node.said);
    }
    return node.kind === 'array' ? arrayValue(node.array) : PhpValue.expression();
}

/**
 * What `array` holds, as PHP holds it: a key written twice at its first place, with its last value.
 * @internal
 */
export function arrayValue(array: PhpArray): PhpValue {
    const entries: [string | undefined, PhpValue][] = [];
    const places = new Map<string, number>();
    for (const item of array.items) {
        const held = nodeValue(item.value);
        const place = item.name === undefined ? undefined : places.get(item.name);
        if (place === undefined) {
            if (item.name !== undefined) {
                places.set(item.name, entries.length);
            }
            entries.push([item.name, held]);
        } else {
            entries[place] = [item.name, held];
        }
    }
    return PhpValue.array(entries);
}

/**
 * `text` with each of `splices`, which do not overlap, made: written from the start on, so that the
 * text is copied once however many there are, as an aligned group of many elements makes one for
 * each.
 */
function spliced(text: string, splices: readonly Splice[]): string {
    const parts: string[] = [];
    let from = 0;
    for (const [start, end, fresh] of [...splices].sort((one, other) => one[0] - other[0])) {
        parts.push(text.slice(from, start), fresh);
        from = end;
    }
    parts.push(text.slice(from));
    return parts.join('');
}

/**
 * Whether the arrays of `value` are nested more than `most` deep, an array in no other one deep:
 * found on a stack of its own, and never looked for past `most`, so that no value is too deep to be
 * asked about.
 */
function nestedPast(value: PhpValue, most: number): boolean {
    const open: [PhpValue, number][] = [[value, 0]];
    for (let next = open.pop(); next !== undefined; next = open.pop()) {
        const [held, outer] = next;
        if (held.kind === 'array') {
            const depth = outer + 1;
            if (depth > most) {
                return true;
            }
            for (const [, inner] of held.entries()) {
                open.push([inner, depth]);
            }
        }
    }
    return false;
}

/**
 * Refuses `value` written at a path of `deep` steps where the file would then nest arrays past
 * `MOST_DEPTH`: the element is in an array `deep` deep, and each level of the value's arrays is one
 * more. Such a file is refused when it is read back, but writing the value, and comparing it with
 * the one there, take a call for each level, so a value or a path deep enough would use up the
 * stack first. The value is the reason, not the file, so the refusal is at no place.
 */
function within(deep: number, value: PhpValue, steps: readonly string[]): void {
    if (deep > MOST_DEPTH || nestedPast(value, MOST_DEPTH - deep)) {
        throw new EditRefusal('too_deep', undefined, steps);
    }
}

/**
 * Whether `value` holds an expression anywhere: looked for on a stack of its own, as a value is as
 * deep as its caller makes it.
 */
function expressed(value: PhpValue): boolean {
    const open = [value];
    for (let held = open.pop(); held !== undefined; held = open.pop()) {
        if (held.kind === 'expression') {
            return true;
        }
        for (const [, inner] of held.entries()) {
            open.push(inner);
        }
    }
    return false;
}

/** Whether `text` is nothing but spaces, tabs and line ends. */
function blank(text: string): boolean {
    return /^[ \t\n\r]*$/u.test(text);
}

/** Whether `text` holds a control character but the tab. */
function controlled(text: string): boolean {
    return /[^\P{Cc}\t]/u.test(text);
}

/**
 * @internal An edit of the file `text`, whose array is `root`, which writes no further than the
 * `most` bytes the file may have.
 */
export class Edit {
    readonly #layout: Layout;
    readonly #root: PhpArray;
    readonly #style: Style;
    readonly #most: number;

    constructor(layout: Layout, root: PhpArray, most: number) {
        this.#layout = layout;
        this.#root = root;
        this.#style = layout.style(root);
        this.#most = most;
    }

    #walk(steps: readonly string[]): Walk {
        let array = this.#root;
        for (const [depth, step] of steps.entries()) {
            const found = itemOf(array, step);
            if (found === undefined) {
                return { kind: 'missing', array, depth, step };
            }
            if (depth === steps.length - 1) {
                return { kind: 'found', array, index: found[0], item: found[1] };
            }
            if (found[1].value.kind !== 'array') {
                return { kind: 'blocked', item: found[1] };
            }
            array = found[1].value.array;
        }
        return { kind: 'root' };
    }

    #found(steps: readonly string[]): [PhpArray, number, Item] {
        const walk = this.#walk(steps);
        switch (walk.kind) {
            case 'found':
                return [walk.array, walk.index, walk.item];
            case 'root':
                throw new EditRefusal('no_path', this.#root.start, steps);
            case 'missing':
                throw new EditRefusal('no_path', walk.array.start, steps);
            case 'blocked':
                throw new EditRefusal('mismatch', nodeAt(walk.item.value).start, steps);
        }
    }

    set(steps: readonly string[], value: PhpValue): string | undefined {
        within(steps.length, value, steps);
        const [array, index, item] = this.#found(steps);
        return this.#written(array, index, item, value, steps);
    }

    put(steps: readonly string[], value: PhpValue): string | undefined {
        within(steps.length, value, steps);
        const walk = this.#walk(steps);
        if (walk.kind !== 'missing') {
            return this.set(steps, value);
        }
        const key = walk.step;
        const wrapped = steps
            .slice(walk.depth + 1)
            .reduceRight((inner, step) => PhpValue.array([[step, inner]]), value);
        return this.#added(walk.array, walk.array.items.length, key, wrapped, steps);
    }

    insert(
        steps: readonly string[],
        index: number | undefined,
        key: string,
        value: PhpValue,
    ): string {
        const path = [...steps, key];
        within(path.length, value, path);
        const walk = this.#walk(steps);
        let array: PhpArray;
        if (walk.kind === 'root') {
            array = this.#root;
        } else if (walk.kind === 'found') {
            const node = walk.item.value;
            if (node.kind !== 'array') {
                throw new EditRefusal('mismatch', nodeAt(node).start, steps);
            }
            array = node.array;
        } else if (walk.kind === 'missing') {
            throw new EditRefusal('no_path', walk.array.start, steps);
        } else {
            throw new EditRefusal('mismatch', nodeAt(walk.item.value).start, steps);
        }
        const there = itemOf(array, key);
        if (there !== undefined) {
            throw new EditRefusal('key_exists', there[1].key?.start ?? there[1].start, path);
        }
        const at = index ?? array.items.length;
        if (at > array.items.length) {
            throw new EditRefusal('no_path', array.start, path);
        }
        return this.#added(array, at, key, value, path);
    }

    /** The text with `value` written over the element at `index` of `array`; nothing where it says it. */
    #written(
        array: PhpArray,
        index: number,
        item: Item,
        value: PhpValue,
        steps: readonly string[],
    ): string | undefined {
        const old = item.value;
        if (nodeValue(old).equals(value)) {
            return undefined;
        }
        const at = nodeAt(old);
        const text = this.#layout.text;
        const fresh = value.said();
        let made: string | undefined;
        if (
            old.kind === 'text' &&
            fresh !== undefined &&
            (old.quote === '"' || !controlled(fresh))
        ) {
            made = changed(text.slice(at.start, at.end), fresh);
        }
        if (made === undefined) {
            const layout = this.#layout;
            const inner = old.kind === 'array' ? old.array : undefined;
            const long = (inner ?? array).long;
            const place: Place = layout.lined(inner ?? array)
                ? {
                      lined: true,
                      long,
                      indent: layout.indent(item.start),
                      aligned:
                          inner === undefined
                              ? layout.aligned(array, layout.group(array, index)) !== undefined
                              : layout.aligned(inner, [0, inner.items.length]) !== undefined,
                  }
                : { lined: false, long };
            made = this.#value(value, place, steps);
        }
        return spliced(text, [[at.start, at.end, made]]);
    }

    /** `text` in quotes: `quote`, or double quotes where it holds a control character but the tab. */
    #text(text: string, quote: Quote): string {
        return quoted(text, controlled(text) ? '"' : quote);
    }

    /** The key `name`: an integer where PHP reads it as one, and a string in `quote` otherwise. */
    #key(name: string, quote: Quote): string {
        return integer(name) === undefined ? this.#text(name, quote) : name;
    }

    /** The element of `key` and `value`, the key's `=>` in `column` where aligned, after a space otherwise. */
    #element(
        key: string | undefined,
        value: string,
        indent: number,
        column: number | undefined,
    ): string {
        return `${this.#keyed(key, indent, column)}${value}`;
    }

    /** What comes before an element's value: its key and `=>`, as an element is written with them. */
    #keyed(key: string | undefined, indent: number, column: number | undefined): string {
        if (key === undefined) {
            return '';
        }
        const written = this.#key(key, this.#style.quote);
        const width = indent + chars(written);
        const pad = column === undefined ? 1 : Math.max(column - width, 1);
        return `${written}${' '.repeat(pad)}=> `;
    }

    /**
     * `value` written at `place`, or the refusal of an expression. An array whose keys are `0`, `1`
     * and so on in order is written with none.
     *
     * It is written only until it is longer than the file's bytes. Each level of an array on lines of
     * its own is indented a step deeper than the one it is in, by as much as the file indents, so
     * what a file of wide indentation is given grows with the square of how deep it nests: what
     * passes the bytes a file may have is refused for them when it is read back, so it is written no
     * further. A string is no longer than its UTF-8, so one past the bytes is past as many. An
     * expression is looked for first, so that one is refused wherever it is.
     */
    #value(value: PhpValue, place: Place, steps: readonly string[]): string {
        if (expressed(value)) {
            throw new EditRefusal('php_expression', undefined, steps);
        }
        const out = { text: '' };
        this.#write(value, place, out);
        return out.text;
    }

    /** `value`, which holds no expression, written at `place` onto `out`, as `#value` writes it. */
    #write(value: PhpValue, place: Place, out: { text: string }): void {
        const fresh = value.said();
        if (fresh !== undefined) {
            out.text += this.#text(fresh, this.#style.quote);
            return;
        }
        const [open, close] = place.long ? ['array(', ')'] : ['[', ']'];
        const entries = value.entries();
        out.text += open;
        if (entries.length === 0) {
            out.text += close;
            return;
        }
        const listed = entries.every(([key], index) => key === String(index));
        const keyOf = (key: string | undefined): string | undefined => (listed ? undefined : key);
        if (!place.lined) {
            this.#writeLine(entries, keyOf, place, out);
            out.text += close;
            return;
        }
        const end = this.#style.end;
        out.text += end;
        const inner: Place = { ...place, indent: `${place.indent}${this.#style.unit}` };
        const width = chars(inner.indent);
        const column = place.aligned ? this.#column(entries, keyOf, width) : undefined;
        for (const [index, [key, held]] of entries.entries()) {
            if (out.text.length > this.#most) {
                return;
            }
            out.text += `${inner.indent}${this.#keyed(keyOf(key), width, column)}`;
            this.#write(held, inner, out);
            const comma = index === entries.length - 1 && !this.#style.trailing ? '' : ',';
            out.text += `${comma}${end}`;
        }
        out.text += `${place.indent}${close}`;
    }

    /**
     * The `entries` of an array on one line written at `place` onto `out`, each after the one before
     * it. An array on one line is written with no indentation, so its place is the one it is in, and
     * it is no longer than the value.
     */
    #writeLine(
        entries: readonly [string | undefined, PhpValue][],
        keyOf: (key: string | undefined) => string | undefined,
        place: Place,
        out: { text: string },
    ): void {
        for (const [index, [key, held]] of entries.entries()) {
            out.text += `${index > 0 ? ', ' : ''}${this.#keyed(keyOf(key), 0, undefined)}`;
            this.#write(held, place, out);
        }
    }

    /**
     * The column the values of an aligned array's `entries` start at: one past the widest key
     * `keyOf` shows, the keys starting at `width`.
     */
    #column(
        entries: readonly [string | undefined, PhpValue][],
        keyOf: (key: string | undefined) => string | undefined,
        width: number,
    ): number {
        const widths = entries.flatMap(([key]) => {
            const shown = keyOf(key);
            return shown === undefined ? [] : [chars(this.#key(shown, this.#style.quote))];
        });
        return width + largest(widths, 0) + 1;
    }

    /** The text with the key `key` and `value` added to `array` at `index` among its elements. */
    #added(
        array: PhpArray,
        index: number,
        key: string,
        value: PhpValue,
        steps: readonly string[],
    ): string {
        const items = array.items;
        // An array that writes no key, added to after its last element with the key PHP gives it
        // there, is written with none.
        const listed =
            items.every((item) => item.key === undefined) &&
            index === items.length &&
            key === String(items.length);
        const shown = listed ? undefined : key;
        const spot = this.#spot(array, index);
        let splices: Splice[] = [];
        let column: number | undefined;
        let place: Place = { lined: false, long: array.long };
        if (spot.kind === 'line') {
            [splices, column] = this.#aligned(array, index, shown, spot.indent);
            place = {
                lined: true,
                long: array.long,
                indent: spot.indent,
                aligned: column !== undefined,
            };
        }
        const element = this.#element(
            shown,
            this.#value(value, place, steps),
            place.lined ? chars(place.indent) : 0,
            column,
        );
        const all: Splice[] = [...splices];
        if (spot.kind === 'line') {
            if (spot.missing !== undefined) {
                all.push([spot.missing, spot.missing, ',']);
            }
            const comma = spot.comma ? ',' : '';
            all.push([spot.at, spot.at, `${spot.indent}${element}${comma}${this.#style.end}`]);
        } else {
            all.push([spot.start, spot.end, `${spot.before}${element}${spot.after}`]);
        }
        append(all, this.#kept(items.slice(0, index), key, items.slice(index)));
        return spliced(this.#layout.text, all);
    }

    /**
     * The key PHP gave each of the elements `after` that is written with none, written before it
     * where PHP would number it otherwise once an edit leaves `before` ahead of them and, where it
     * writes one, the key `edited` after those: an edit moves no key but its own. A key PHP gives
     * is an integer, written as one; one after a key PHP works out when it runs is not known, so
     * none is written for it.
     */
    #kept(before: readonly Item[], edited: string | undefined, after: readonly Item[]): Splice[] {
        const numbers = new Numbers();
        for (const item of before) {
            numbers.take(item.name);
        }
        if (edited !== undefined) {
            numbers.take(edited);
        }
        const splices: Splice[] = [];
        for (const item of after) {
            if (
                item.key === undefined &&
                item.name !== undefined &&
                numbers.given() !== item.name
            ) {
                const key = this.#key(item.name, this.#style.quote);
                splices.push([item.start, item.start, `${key} => `]);
            }
            numbers.take(item.name);
        }
        return splices;
    }

    /** Where an element added to `array` at `index` goes. */
    #spot(array: PhpArray, index: number): Spot {
        const layout = this.#layout;
        const lined = layout.lined(array);
        const at = array.items[index];
        const last = array.items[index - 1];
        const inline = (where: number, before: string, after: string): Spot => ({
            kind: 'inline',
            start: where,
            end: where,
            before,
            after,
        });
        if (at !== undefined) {
            if (lined && layout.heads(at.start)) {
                return {
                    kind: 'line',
                    at: layout.blockStart(layout.lower(array, index), at),
                    indent: layout.indent(at.start),
                    comma: true,
                    missing: undefined,
                };
            }
            return inline(at.start, '', ', ');
        }
        if (last !== undefined) {
            const tail = layout.tail(last);
            if (tail.line !== undefined && lined) {
                return {
                    kind: 'line',
                    at: tail.line,
                    indent: layout.indent(last.start),
                    comma: tail.comma !== undefined,
                    missing: tail.comma === undefined ? last.end : undefined,
                };
            }
            return inline(last.end, ', ', '');
        }
        const close = closeOf(array);
        if (lined && layout.heads(close)) {
            return {
                kind: 'line',
                at: layout.lineStart(close),
                indent: `${layout.indent(close)}${this.#style.unit}`,
                comma: this.#style.trailing,
                missing: undefined,
            };
        }
        const inside = layout.text.slice(array.open, close);
        return blank(inside)
            ? { kind: 'inline', start: array.open, end: close, before: '', after: '' }
            : inline(close, '', '');
    }

    /**
     * The column the `=>` of an element of `array` at `index` with `key`, on a line that starts with
     * `indent`, goes in where its group is aligned, and the space before the others' to keep them so
     * where the key is too wide for their column.
     */
    #aligned(
        array: PhpArray,
        index: number,
        key: string | undefined,
        indent: string,
    ): [Splice[], number | undefined] {
        const layout = this.#layout;
        // The element joins the group of the one it is written above, or of the one before it last.
        const near = index < array.items.length ? index : Math.max(index - 1, 0);
        const group = layout.group(array, near);
        const column = layout.aligned(array, group);
        if (column === undefined || key === undefined) {
            return [[], undefined];
        }
        const width = chars(indent) + chars(this.#key(key, this.#style.quote));
        if (width < column) {
            return [[], column];
        }
        const realigned = width + 1;
        return [this.#realigned(array, group, realigned, undefined), realigned];
    }

    /** The space before the `=>` of each element `group` of `array` but `skip`, so each is in `column`. */
    #realigned(
        array: PhpArray,
        group: readonly [number, number],
        column: number,
        skip: number | undefined,
    ): Splice[] {
        const splices: Splice[] = [];
        // The column is as far out as the caller's key is wide, and each element of the group is
        // padded out to it, so the pads stop once they pass the bytes the file may have: the file
        // holds each pad written, so it is refused for its bytes once it is read back, at a byte
        // before the elements left as they were.
        let padded = 0;
        for (const [offset, item] of array.items.slice(group[0], group[1]).entries()) {
            const index = group[0] + offset;
            if (item.key === undefined || item.arrow === undefined || index === skip) {
                continue;
            }
            if (padded > this.#most) {
                break;
            }
            const pad = Math.max(column - this.#layout.column(item.key.end), 1);
            padded += pad;
            splices.push([item.key.end, item.arrow, ' '.repeat(pad)]);
        }
        return splices;
    }

    remove(steps: readonly string[]): string {
        const [array, index, item] = this.#found(steps);
        const layout = this.#layout;
        const items = array.items;
        const before = items[index - 1];
        const after = items[index + 1];
        const tail = layout.tail(item);
        const splices: Splice[] = [];
        let range: [number, number];
        if (layout.heads(item.start) && tail.line !== undefined) {
            // The comma before an element that was last with none after it goes too, so that the
            // array still has none.
            const comma = before === undefined ? undefined : layout.tail(before).comma;
            // An element with no comma after it is the last.
            if (tail.comma === undefined && comma !== undefined) {
                splices.push([comma, comma + 1, '']);
            }
            range = [layout.blockStart(layout.lower(array, index), item), tail.line];
        } else if (after !== undefined && (tail.line === undefined || before === undefined)) {
            range = [item.start, after.start];
        } else if (before === undefined) {
            range = [array.open, closeOf(array)];
        } else {
            range = [before.end, item.end];
        }
        // An array left with nothing but space in it is written empty.
        const text = layout.text;
        const left = text.slice(array.open, range[0]) + text.slice(range[1], closeOf(array));
        // What is left holds the other elements, where there are any.
        const empty = blank(left);
        splices.push(empty ? [array.open, closeOf(array), ''] : [range[0], range[1], '']);
        // An element written with no key is taken out of a list, which closes up behind it as PHP
        // numbers a list; the elements after one written with a key keep theirs.
        if (item.key !== undefined) {
            append(splices, this.#kept(items.slice(0, index), undefined, items.slice(index + 1)));
        }
        return spliced(text, splices);
    }

    rename(steps: readonly string[], key: string): string | undefined {
        const [array, index, item] = this.#found(steps);
        const layout = this.#layout;
        if (item.name === key) {
            return undefined;
        }
        const there = itemOf(array, key);
        if (there !== undefined) {
            throw new EditRefusal('key_exists', there[1].key?.start ?? there[1].start, steps);
        }
        const text = layout.text;
        const old =
            item.key === undefined ? undefined : said(text.slice(item.key.start, item.key.end));
        const written =
            old === undefined ? this.#key(key, this.#style.quote) : this.#text(key, old.quote);
        const start = item.key?.start ?? item.start;
        const group = layout.group(array, index);
        const column = layout.aligned(array, group);
        const width = layout.column(start) + chars(written);
        let splices: Splice[] = [];
        let pad = 1;
        if (column !== undefined && width < column) {
            pad = column - width;
        } else if (column !== undefined) {
            splices = this.#realigned(array, group, width + 1, index);
        }
        const spaced = `${written}${' '.repeat(pad)}`;
        if (item.key !== undefined && item.arrow !== undefined && column !== undefined) {
            splices.push([item.key.start, item.arrow, spaced]);
        } else if (item.key === undefined) {
            splices.push([start, start, `${spaced}=> `]);
        } else {
            splices.push([item.key.start, item.key.end, written]);
        }
        append(splices, this.#kept(array.items.slice(0, index), key, array.items.slice(index + 1)));
        return spliced(text, splices);
    }
}
