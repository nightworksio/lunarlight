// A TOML file's structure: its tables, keys and values, each with where it is written, read so that
// a value can be written over, a key added and one taken out with every other character as it was,
// as the Rust crate's `Toml` reads it.
//
// The structure is read as TOML 1.1 has it, and so is what decides where a value starts and ends:
// a header's and a key's spelling, the strings and their escapes, the arrays and the inline tables,
// a comment and a line end. A table or a key defined twice is refused as a TOML reader refuses it,
// which is also what tells which of them an edit would change. How a number or a date is spelt is
// not read: no edit here changes it, and the program that reads the file refuses it there.
//
// Every character that decides the structure is ASCII, so the text is read by its UTF-16 units,
// each place in it a unit's index, and only the place an error names is counted in bytes of UTF-8.
//
// Every loop takes another turn only where the one before read a character, so one whose reading
// goes wrong ends at once rather than turning on the same character for ever; arrays and inline
// tables nested in one another are read on a stack of their own, at most `MOST_DEPTH` deep.

import type { TomlReason } from './place.ts';
import { unescaped } from './place.ts';
import { bareKey, control } from './value.ts';
import { Document } from './walk.ts';

/**
 * How deep arrays and inline tables may be nested in one another before the file is refused: as
 * deep as the Rust crate reads them. A value is held as deep as it is nested, so the bound is what
 * keeps a file of nothing but brackets from taking the stack a value is read back on.
 */
export const MOST_DEPTH = 80;

/**
 * How a table comes to be: the file's own, one a header names, one only named on the way to a
 * header's, which a header of its own may still define, one a dotted key makes, an item of an array
 * of tables, or an inline table.
 */
export type How = 'root' | 'header' | 'implicit' | 'dotted' | 'item' | 'inline';

/** What a string or a bare value is written as. */
export type Scalar = 'basic' | 'multi_basic' | 'literal' | 'multi_literal' | 'bare';

/** A table, with the keys it holds and where a line written into it goes. */
export interface Table {
    how: How;
    /** The node under each key. */
    readonly keys: Map<string, number>;
    /** For a header's table and an item, where its header's line starts: its section runs to `last`. */
    header: number | undefined;
    /** Where a line written into it goes: after the last line that writes in it, or its header's. */
    last: number;
    /** The setting written on that last line, whose indentation a line added takes. */
    lastEntry: number | undefined;
    /** For a dotted table, the table whose section or braces write it. */
    owner: number;
}

/** A table, an array of tables, or a value, and where it is written. */
export type Node = Held & (Root | Member);

/** The file's own table, which is in none and has no key. */
interface Root {
    readonly parent: undefined;
    readonly key?: undefined;
}

/** A node in another. */
interface Member {
    readonly parent: number;
    /** Its key in its parent, or its index as an item. */
    readonly key: string;
}

/** What every node holds. */
interface Held {
    /** A table, an array of tables, an array, or what a scalar is written as. */
    shape: 'table' | 'tables' | 'array' | Scalar;
    /** What it holds where it is a table. */
    table: Table | undefined;
    /** The items of an array or of an array of tables. */
    readonly items: number[];
    /** The first character that names it: its key's, or an item's own. */
    readonly at: number;
    /** Where its value is written; empty for a table no value writes. */
    value: [number, number];
    /** For a value set on a line of its own: its lines, from the first's start to the last's end. */
    line: [number, number] | undefined;
    /** For an item of an array or an entry of an inline table: which member of which it is. */
    member: [number, number] | undefined;
    /** For an array or an inline table: each member, from its first character to its value's end. */
    readonly members: [number, number][];
    /** Every key that names it, in a header or a dotted key, in order: a key renamed is written at each. */
    readonly names: [number, number][];
}

/** Why and where the file is refused: as a reader refuses it, or for nesting past `MOST_DEPTH`. */
export class Refusal extends Error {
    readonly reason: TomlReason | 'too_deep';
    readonly at: number;

    constructor(reason: TomlReason | 'too_deep', at: number) {
        super(reason);
        this.reason = reason;
        this.at = at;
    }
}

/**
 * What a path names: a node, a key the table `missing` lacks at step `depth`, or nothing past the
 * value or array `blocked`, which the step is of another kind for where `mismatch`, a key into a
 * value or an array, and otherwise an index past its end.
 */
export type Walk =
    | { readonly found: number }
    | { readonly missing: number; readonly depth: number }
    | { readonly blocked: number; readonly mismatch: boolean };

/** A key of a dotted key, and where it starts and ends. */
interface Step {
    readonly key: string;
    readonly start: number;
    readonly end: number;
}

/** A dotted key: the keys on its way, and its last, which it names. */
interface Keys {
    readonly path: readonly Step[];
    readonly last: Step;
}

/** An array or an inline table a value is read in, where its bracket is, and whether a value was last. */
interface Frame {
    readonly node: number;
    readonly start: number;
    after: boolean;
}

/** The structure of the TOML `text`. @throws {Refusal} where a TOML reader refuses it */
export function read(text: string): Document {
    const reader = new Reader(text);
    const start = reader.document();
    return new Document(reader.nodes, reader.sections, start);
}

/** A control character no TOML string or comment holds as it is: any but the tab, and DEL. */
const CONTROL = /[\0-\b\n-\u001F\u007F]/u;

/** How many hexadecimal digits the code each letter starts has. */
const CODES: Readonly<Record<string, number>> = { x: 2, u: 4, U: 8 };

const refused = (at: number): Refusal => new Refusal('toml', at);
const twice = (at: number): Refusal => new Refusal('duplicate_key', at);

/** Whether `character` may be in a bare value: a boolean's, a number's or a date's. */
const bareValue = (character: string): boolean => /[\w+.:-]/u.test(character);

/**
 * The node at `index` of `nodes`. Every index a node is named by is one the reader handed out as
 * it added the node, so one that names none is a fault of this package, thrown as such.
 *
 * @throws {RangeError} where `nodes` holds no node at `index`
 */
export function nodeAt(nodes: readonly Node[], index: number): Node {
    const node = nodes[index];
    if (node === undefined) {
        throw new RangeError(`the TOML document has no node ${String(index)}`);
    }
    return node;
}

/**
 * The table the node at `index` of `nodes` holds, where the reader made it as one.
 *
 * @throws {RangeError} where it is no table, as {@link nodeAt} says
 */
export function tableAt(nodes: readonly Node[], index: number): Table {
    const held = nodeAt(nodes, index).table;
    if (held === undefined) {
        throw new RangeError(`the node ${String(index)} of the TOML document is no table`);
    }
    return held;
}

function table(how: How, owner: number, last = 0): Table {
    return { how, keys: new Map(), header: undefined, last, lastEntry: undefined, owner };
}

class Reader {
    readonly text: string;
    /** The next character to read. */
    i = 0;
    readonly nodes: Node[] = [];
    readonly sections: [number, number][] = [];

    constructor(text: string) {
        this.text = text;
    }

    char(ahead = 0): string {
        return this.text.charAt(this.i + ahead);
    }

    advance(by: number): void {
        this.i = Math.min(this.i + by, this.text.length);
    }

    /** How many characters from the cursor on `holds` holds for. */
    run(holds: (character: string) => boolean): number {
        let count = 0;
        // Past the end is no character, which a test of what a character is not would take.
        while (this.char(count) !== '' && holds(this.char(count))) {
            count += 1;
        }
        return count;
    }

    spaces(): void {
        this.advance(this.run((character) => character === ' ' || character === '\t'));
    }

    node(index: number): Node {
        return nodeAt(this.nodes, index);
    }

    /** The file, line by line; where it starts after a byte order mark. */
    document(): number {
        if (this.text.startsWith('\uFEFF')) {
            this.advance(1);
        }
        const start = this.i;
        this.nodes.push({
            parent: undefined,
            shape: 'table',
            table: table('root', 0, start),
            items: [],
            at: start,
            value: [start, start],
            line: undefined,
            member: undefined,
            members: [],
            names: [],
        });
        // The table the lines are written into: the file's own, until a header opens another.
        let into = 0;
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            const line = this.i;
            this.spaces();
            const character = this.char();
            if (character === '[') {
                into = this.header(line);
            } else if (character === '#' || character === '\r' || character === '\n') {
                this.end();
            } else if (character !== '') {
                this.entry(into, line);
            }
        }
        return start;
    }

    /** Past what may end a line, a comment among it, and the line end: where the next line starts. */
    end(): number {
        this.spaces();
        if (this.char() === '#') {
            this.comment();
        }
        const character = this.char();
        if (character === '\n' || (character === '\r' && this.char(1) === '\n')) {
            this.advance(character === '\n' ? 1 : 2);
        } else if (character !== '') {
            throw refused(this.i);
        }
        return this.i;
    }

    /**
     * Past a comment, from its `#` up to its line end: one that holds a control character but the
     * tab is refused, a `\r` among them unless a `\n` follows it. The `#` is no control character,
     * so it is read with the rest.
     */
    comment(): void {
        const length = this.run((character) => character !== '\n');
        let body = this.text.slice(this.i, this.i + length);
        if (this.char(length) === '\n' && body.endsWith('\r')) {
            body = body.slice(0, -1);
        }
        const found = body.search(CONTROL);
        if (found !== -1) {
            throw refused(this.i + found);
        }
        this.advance(length);
    }

    /** Past a header's line, `[a.b]` or `[[a.b]]` and what may end it: the table it opens. */
    header(line: number): number {
        const array = this.char(1) === '[';
        const brackets = array ? 2 : 1;
        this.advance(brackets);
        const steps = this.keys();
        for (let closed = 0; closed < brackets; closed += 1) {
            if (this.char() !== ']') {
                throw refused(this.i);
            }
            this.advance(1);
        }
        const end = this.end();
        const opened = this.open(steps, array);
        const held = tableAt(this.nodes, opened);
        held.header = line;
        held.last = end;
        this.sections.push([opened, line]);
        return opened;
    }

    /** The keys of a dotted key at the cursor, each with where it starts. There is at least one. */
    keys(): Keys {
        const path: Step[] = [];
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            this.spaces();
            const start = this.i;
            const character = this.char();
            let key: string;
            if (character === '"') {
                key = unescaped(this.text.slice(...this.basic()));
            } else if (character === "'") {
                key = this.text.slice(...this.literal());
            } else if (bareKey(character)) {
                this.advance(this.run(bareKey));
                key = this.text.slice(start, this.i);
            } else {
                break;
            }
            const step = { key, start, end: this.i };
            this.spaces();
            if (this.char() !== '.') {
                return { path, last: step };
            }
            path.push(step);
            this.advance(1);
        }
        throw refused(this.i);
    }

    /** The node `key` names in the table `index`. */
    child(index: number, key: string): number | undefined {
        return this.node(index).table?.keys.get(key);
    }

    /** A node of `shape` under `key` of the table `parent`, named at `at`. */
    add(parent: number, key: string, at: number, shape: Node['shape'], held?: Table): number {
        const index = this.nodes.length;
        this.nodes.push({
            parent,
            key,
            shape,
            table: held,
            items: [],
            at,
            value: [at, at],
            line: undefined,
            member: undefined,
            members: [],
            names: [],
        });
        this.node(parent).table?.keys.set(key, index);
        return index;
    }

    /** Another item of the array of tables `tables`, named at `at`. */
    item(tables: number, at: number): number {
        const { items } = this.node(tables);
        const index = this.add(tables, String(items.length), at, 'table', table('item', 0));
        items.push(index);
        return index;
    }

    /**
     * The table a header of `steps` opens, `array` where it is `[[…]]`: each step but the last a
     * table it passes through, made where it is not yet, and an array of tables's last item; the
     * last a table no header defined yet, or an array of tables another item is added to.
     */
    open({ path, last }: Keys, array: boolean): number {
        let at = 0;
        for (const step of path) {
            const named =
                this.child(at, step.key) ??
                this.add(at, step.key, step.start, 'table', table('implicit', 0));
            const held = this.named(named, step);
            if (held.shape === 'tables') {
                // An array of tables is made with its first item, and each item is added after the
                // last, so the last is the greatest. It is read alone, as the crate reads it: a
                // header through an array of many items costs no more than one through one.
                at = held.items.slice(-1).reduce((_, last) => last, named);
            } else if (held.table !== undefined && held.table.how !== 'inline') {
                at = named;
            } else {
                throw twice(step.start);
            }
        }
        const child = this.child(at, last.key);
        if (child === undefined) {
            if (!array) {
                const opened = this.add(at, last.key, last.start, 'table', table('header', 0));
                this.named(opened, last);
                return opened;
            }
            const tables = this.add(at, last.key, last.start, 'tables');
            this.named(tables, last);
            return this.item(tables, last.start);
        }
        const held = this.node(child);
        if (!array && held.table?.how === 'implicit') {
            held.table.how = 'header';
            this.named(child, last);
            return child;
        }
        if (array && held.shape === 'tables') {
            this.named(child, last);
            return this.item(child, last.start);
        }
        throw twice(last.start);
    }

    /** Notes that the key `step` names the node `index`, and answers the node. */
    named(index: number, { start, end }: Step): Node {
        const held = this.node(index);
        held.names.push([start, end]);
        return held;
    }

    /** Past a setting's line, `key = value` and what may end it, which starts at `line`. */
    entry(into: number, line: number): void {
        const steps = this.keys();
        if (this.char() !== '=') {
            throw refused(this.i);
        }
        this.advance(1);
        this.spaces();
        const leaf = this.place(into, steps);
        this.value(leaf);
        const end = this.end();
        const held = this.node(leaf);
        held.line = [line, end];
        // Every table the line writes in, the dotted ones on its way and the section's own, ends at
        // it.
        for (
            let at = held.parent;
            at !== undefined;
            at = at === into ? undefined : this.node(at).parent
        ) {
            const written = tableAt(this.nodes, at);
            written.last = end;
            written.lastEntry = leaf;
        }
    }

    /**
     * The node a dotted key of `steps` sets in `container`, a section's table or an inline table:
     * each step but the last a table a dotted key made, and the last a key no table holds yet.
     */
    place(container: number, { path, last }: Keys): number {
        let at = container;
        for (const step of path) {
            const child = this.child(at, step.key);
            const held = child === undefined ? undefined : this.node(child).table;
            if (child === undefined) {
                at = this.add(at, step.key, step.start, 'table', table('dotted', container));
            } else if (held?.how === 'dotted') {
                at = child;
            } else if (held?.how === 'implicit') {
                // A table only named on the way to a header's is defined by the dotted key, as a
                // TOML reader takes it, and no header defines it after.
                held.how = 'dotted';
                held.owner = container;
                at = child;
            } else {
                throw twice(step.start);
            }
            this.named(at, step);
        }
        if (this.child(at, last.key) !== undefined) {
            throw twice(last.start);
        }
        const leaf = this.add(at, last.key, last.start, 'bare');
        this.named(leaf, last);
        return leaf;
    }

    /** Past the value at the cursor, read into `index`, with the arrays and the inline tables within. */
    value(index: number): void {
        const frames: Frame[] = [];
        let into = index;
        // Each round passes a byte or is refused: `begun` passes the bracket of a frame it opens,
        // and `next` refuses what follows a value where it passes nothing.
        for (;;) {
            this.begun(into, frames);
            const member = this.next(frames);
            if (member === undefined) {
                return;
            }
            into = member;
        }
    }

    /**
     * Past the start of the value at the cursor, read into `index`: an array or an inline table
     * opened as the innermost of `frames`, or a scalar read whole, after which its frame takes a
     * comma. A value that would open a frame past {@link MOST_DEPTH} is refused where it starts.
     */
    begun(index: number, frames: Frame[]): void {
        const start = this.i;
        const character = this.char();
        const held = this.node(index);
        if (character === '[' || character === '{') {
            if (frames.length >= MOST_DEPTH) {
                throw new Refusal('too_deep', start);
            }
            this.advance(1);
            held.shape = character === '[' ? 'array' : 'table';
            held.table = character === '[' ? undefined : table('inline', 0);
            frames.push({ node: index, start, after: false });
            return;
        }
        held.shape = this.scalar();
        this.done(index, start);
        const frame = frames.at(-1);
        if (frame !== undefined) {
            frame.after = true;
        }
    }

    /** The value `index`, read from `start` to the cursor: its member's end where it is one. */
    done(index: number, start: number): void {
        const held = this.node(index);
        held.value = [start, this.i];
        const span =
            held.member === undefined
                ? undefined
                : this.node(held.member[0]).members[held.member[1]];
        if (span !== undefined) {
            span[1] = this.i;
        }
    }

    /**
     * Past what follows a value in the innermost of `frames`, the brackets that close frames on the
     * way among it, up to the next value: the node it is read into, or none where the last frame
     * closes.
     */
    next(frames: Frame[]): number | undefined {
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            const frame = frames.at(-1);
            if (frame === undefined) {
                return undefined;
            }
            this.blank();
            const array = this.node(frame.node).shape === 'array';
            const character = this.char();
            if (character === (array ? ']' : '}')) {
                this.advance(1);
                this.done(frame.node, frame.start);
                frames.pop();
                const outer = frames.at(-1);
                if (outer !== undefined) {
                    outer.after = true;
                }
            } else if (character === ',' && frame.after) {
                this.advance(1);
                frame.after = false;
            } else if (!frame.after) {
                // A member at the end of the text is refused where it would start.
                return this.member(frame.node, array);
            }
        }
        throw refused(this.i);
    }

    /** Past the white space, the line ends and the comments between members of a collection. */
    blank(): void {
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            this.spaces();
            const character = this.char();
            if (character === '#') {
                this.comment();
            } else if (character === '\n' || (character === '\r' && this.char(1) === '\n')) {
                // The `\n` after a `\r` is passed in the next round.
                this.advance(1);
            }
        }
    }

    /**
     * The next member of `container`, an array's item or an inline table's entry, whose value
     * starts at the cursor once its keys and its `=` are passed.
     */
    member(container: number, array: boolean): number {
        const start = this.i;
        const held = this.node(container);
        const { members } = held;
        const index = members.length;
        let member: number;
        if (array) {
            member = this.add(container, String(index), start, 'bare');
            held.items.push(member);
        } else {
            const steps = this.keys();
            if (this.char() !== '=') {
                throw refused(this.i);
            }
            this.advance(1);
            this.spaces();
            member = this.place(container, steps);
        }
        members.push([start, start]);
        this.node(member).member = [container, index];
        return member;
    }

    /** Past a string or a bare value at the cursor: what it is written as. */
    scalar(): Scalar {
        const character = this.char();
        const triple = this.char(1) === character && this.char(2) === character;
        if (character === '"') {
            if (triple) {
                this.multiBasic();
                return 'multi_basic';
            }
            this.basic();
            return 'basic';
        }
        if (character === "'") {
            if (triple) {
                this.multiLiteral();
                return 'multi_literal';
            }
            this.literal();
            return 'literal';
        }
        this.bare();
        return 'bare';
    }

    /**
     * Past a bare value: a boolean, or a word a number, a date or a time starts as, and a time
     * after a date and a space.
     */
    bare(): void {
        const start = this.i;
        this.advance(this.run(bareValue));
        const first = this.text.slice(start, this.i);
        if (!/^(?:true|false|inf|nan)$|^[\d+-]/u.test(first)) {
            throw refused(start);
        }
        if (/^\d{4}-\d{2}-\d{2}$/u.test(first) && this.char() === ' ' && /\d/u.test(this.char(1))) {
            this.advance(1);
            this.advance(this.run(bareValue));
        }
    }

    /** Past a basic string of one line: where what is between its quotes starts and ends. */
    basic(): [number, number] {
        this.advance(1);
        const start = this.i;
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            this.advance(
                this.run(
                    (character) => character !== '"' && character !== '\\' && !control(character),
                ),
            );
            const character = this.char();
            if (character === '"') {
                this.advance(1);
                return [start, this.i - 1];
            }
            if (character === '\\') {
                this.escape(false);
            }
        }
        throw refused(this.i);
    }

    /** Past a basic string of several lines, its closing quotes and up to two quotes more. */
    multiBasic(): void {
        this.advance(3);
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            this.advance(
                this.run(
                    (character) =>
                        character !== '"' &&
                        character !== '\\' &&
                        (character === '\n' || !control(character)),
                ),
            );
            const character = this.char();
            if (character === '"' && this.closing('"')) {
                return;
            }
            if (character === '\\') {
                this.escape(true);
            } else if (character === '\r' && this.char(1) === '\n') {
                this.advance(2);
            }
        }
        throw refused(this.i);
    }

    /** Past a literal string of one line: where what is between its quotes starts and ends. */
    literal(): [number, number] {
        this.advance(1);
        const start = this.i;
        this.advance(this.run((character) => character !== "'" && !control(character)));
        if (this.char() !== "'") {
            throw refused(this.i);
        }
        this.advance(1);
        return [start, this.i - 1];
    }

    /** Past a literal string of several lines, its closing quotes and up to two quotes more. */
    multiLiteral(): void {
        this.advance(3);
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            this.advance(
                this.run(
                    (character) => character !== "'" && (character === '\n' || !control(character)),
                ),
            );
            const character = this.char();
            if (character === "'" && this.closing("'")) {
                return;
            }
            if (character === '\r' && this.char(1) === '\n') {
                this.advance(2);
            }
        }
        throw refused(this.i);
    }

    /**
     * Past the `quote` at the cursor, in a string of several lines: whether it is the first of the
     * three that close it, which are passed with up to two more before them, the string's last
     * characters.
     */
    closing(quote: string): boolean {
        if (this.char(1) !== quote || this.char(2) !== quote) {
            this.advance(1);
            return false;
        }
        this.advance(
            Math.min(
                this.run((character) => character === quote),
                5,
            ),
        );
        return true;
    }

    /**
     * Past the escape of a basic string at the cursor: one of TOML's, a code of a character among
     * them, or, in a string of several lines, a `\` that ends its line, with the white space and
     * the line ends after it, a `\r` only where a `\n` follows it.
     */
    escape(multi: boolean): void {
        const at = this.i;
        const letter = this.char(1);
        if (multi && /[ \t\r\n]/u.test(letter)) {
            this.advance(1);
            this.spaces();
            if (this.char() !== '\n' && (this.char() !== '\r' || this.char(1) !== '\n')) {
                throw refused(at);
            }
            // The white space and the line ends after it are the string's to pass, as it may hold
            // them.
            return;
        }
        if (/[btnfre"\\]/u.test(letter)) {
            this.advance(2);
            return;
        }
        // A code is two, four or eight hexadecimal digits of a character, which no surrogate is.
        const digits = CODES[letter] ?? 0;
        const code = this.text.slice(at + 2, at + 2 + digits);
        const value = Number.parseInt(code, 16);
        // Nothing is no code, as a letter with none has.
        if (
            !/^[\dA-Fa-f]+$/u.test(code) ||
            code.length !== digits ||
            value > 0x10ffff ||
            (value >= 0xd800 && value <= 0xdfff)
        ) {
            throw refused(at);
        }
        this.advance(digits + 2);
    }
}
