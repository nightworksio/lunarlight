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
// tables nested in one another are read on a stack of their own, at most `DEPTH` deep.

import type { TomlReason } from './toml.ts';
import { unescaped } from './toml.ts';
import { bareKey, control, integer, TomlValue } from './toml-value.ts';

/**
 * How deep arrays and inline tables may be nested in one another before the file is refused: as
 * deep as the Rust crate reads them. A value is held as deep as it is nested, so the bound is what
 * keeps a file of nothing but brackets from taking the stack a value is read back on.
 */
export const DEPTH = 80;

/**
 * How a table comes to be: the file's own, one a header names, one only named on the way to a
 * header's, which a header of its own may still define, one a dotted key makes, an item of an array
 * of tables, or an inline table.
 */
export type How = 'root' | 'header' | 'implicit' | 'dotted' | 'item' | 'inline';

/** What a string or a bare value is written as. */
type Scalar = 'basic' | 'multi_basic' | 'literal' | 'multi_literal' | 'bare';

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
export interface Node {
    readonly parent: number | undefined;
    /** Its key in its parent, or its index as an item. */
    readonly key: string;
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

/** Why and where the file is refused. */
export class Refusal extends Error {
    readonly reason: TomlReason;
    readonly at: number;

    constructor(reason: TomlReason, at: number) {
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
const bareValue = (character: string): boolean => /^[\w+.:-]$/u.test(character);

function table(how: How, owner: number, last = 0): Table {
    return { how, keys: new Map(), header: undefined, last, lastEntry: undefined, owner };
}

class Reader {
    readonly text: string;
    /** The next character to read. */
    i = 0;
    readonly nodes: Node[] = [];
    readonly sections: number[] = [];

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
        while (this.i + count < this.text.length && holds(this.text.charAt(this.i + count))) {
            count += 1;
        }
        return count;
    }

    spaces(): void {
        this.advance(this.run((character) => character === ' ' || character === '\t'));
    }

    node(index: number): Node | undefined {
        return this.nodes[index];
    }

    /** The file, line by line; where it starts after a byte order mark. */
    document(): number {
        if (this.text.startsWith('\uFEFF')) {
            this.advance(1);
        }
        const start = this.i;
        this.nodes.push({
            parent: undefined,
            key: '',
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
     * Past a comment, up to its line end: one that holds a control character but the tab is
     * refused, a `\r` among them unless a `\n` follows it.
     */
    comment(): void {
        this.advance(1);
        const length = this.run((character) => character !== '\n');
        let body = this.text.slice(this.i, this.i + length);
        if (this.char(length) === '\n' && body.endsWith('\r')) {
            body = body.slice(0, -1);
        }
        const found = body.search(CONTROL);
        if (found >= 0) {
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
        const held = this.node(opened)?.table;
        if (held !== undefined) {
            held.header = line;
            held.last = end;
        }
        this.sections.push(opened);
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
        return this.node(index)?.table?.keys.get(key);
    }

    /** How the node `index` came to be, where it is a table. */
    how(index: number | undefined): How | undefined {
        return index === undefined ? undefined : this.node(index)?.table?.how;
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
        this.node(parent)?.table?.keys.set(key, index);
        return index;
    }

    /** Another item of the array of tables `tables`, named at `at`. */
    item(tables: number, at: number): number {
        const items = this.node(tables)?.items ?? [];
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
            if (held?.shape === 'tables') {
                at = held.items.at(-1) ?? named;
            } else if (held?.table !== undefined && held.table.how !== 'inline') {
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
        if (!array && held?.table?.how === 'implicit') {
            held.table.how = 'header';
            this.named(child, last);
            return child;
        }
        if (array && held?.shape === 'tables') {
            this.named(child, last);
            return this.item(child, last.start);
        }
        throw twice(last.start);
    }

    /** Notes that the key `step` names the node `index`, and answers the node. */
    named(index: number, { start, end }: Step): Node | undefined {
        const held = this.node(index);
        held?.names.push([start, end]);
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
        let at: number | undefined;
        if (held !== undefined) {
            held.line = [line, end];
            at = held.parent;
        }
        // Every table the line writes in, the dotted ones on its way and the section's own, ends at
        // it.
        while (at !== undefined) {
            const written = this.node(at);
            if (written?.table !== undefined) {
                written.table.last = end;
                written.table.lastEntry = leaf;
            }
            at = at === into ? undefined : written?.parent;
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
            const held = child === undefined ? undefined : this.node(child)?.table;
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
        let from: number | undefined;
        while (from !== this.i) {
            from = this.i;
            const start = this.i;
            const character = this.char();
            const held = this.node(into);
            if (character === '[' || character === '{') {
                if (frames.length >= DEPTH) {
                    break;
                }
                this.advance(1);
                if (held !== undefined) {
                    held.shape = character === '[' ? 'array' : 'table';
                    held.table = character === '[' ? undefined : table('inline', 0);
                }
                frames.push({ node: into, start, after: false });
            } else {
                const kind = this.scalar();
                if (held !== undefined) {
                    held.shape = kind;
                }
                this.done(into, start);
                const frame = frames.at(-1);
                if (frame !== undefined) {
                    frame.after = true;
                }
            }
            const member = this.next(frames);
            if (member === undefined) {
                return;
            }
            into = member;
        }
        throw refused(this.i);
    }

    /** The value `index`, read from `start` to the cursor: its member's end where it is one. */
    done(index: number, start: number): void {
        const held = this.node(index);
        if (held === undefined) {
            return;
        }
        held.value = [start, this.i];
        const [container, member] = held.member ?? [-1, -1];
        const span = this.node(container)?.members[member];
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
            const array = this.node(frame.node)?.shape === 'array';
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
            } else if (character !== '' && !frame.after) {
                return this.member(frame.node, array);
            } else {
                break;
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
                this.advance(character === '\n' ? 1 : 2);
            }
        }
    }

    /**
     * The next member of `container`, an array's item or an inline table's entry, whose value
     * starts at the cursor once its keys and its `=` are passed.
     */
    member(container: number, array: boolean): number {
        const start = this.i;
        const members = this.node(container)?.members ?? [];
        const index = members.length;
        let member: number;
        if (array) {
            member = this.add(container, String(index), start, 'bare');
            this.node(container)?.items.push(member);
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
        const held = this.node(member);
        if (held !== undefined) {
            held.member = [container, index];
        }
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
        if (multi && /^[ \t\r\n]$/u.test(letter)) {
            this.advance(1);
            this.spaces();
            if (this.char() !== '\n' && (this.char() !== '\r' || this.char(1) !== '\n')) {
                throw refused(at);
            }
            let from: number | undefined;
            while (from !== this.i) {
                from = this.i;
                const character = this.char();
                if (character === '\r' && this.char(1) === '\n') {
                    this.advance(2);
                } else if (/^[ \t\n]$/u.test(character)) {
                    this.advance(1);
                }
            }
            return;
        }
        if (/^[btnfre"\\]$/u.test(letter)) {
            this.advance(2);
            return;
        }
        // A code is two, four or eight hexadecimal digits of a character, which no surrogate is.
        const digits = CODES[letter] ?? 0;
        const code = this.text.slice(at + 2, at + 2 + digits);
        const value = Number.parseInt(code, 16);
        if (
            digits === 0 ||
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

/** A TOML file's structure, read. */
export class Document {
    /** Every table and value, the file's own table first and each other in the order it is named. */
    readonly nodes: readonly Node[];
    /** The tables a header opens, in the order the headers are written. */
    readonly sections: readonly number[];
    /** Where the file starts after a byte order mark. */
    readonly start: number;

    constructor(nodes: readonly Node[], sections: readonly number[], start: number) {
        this.nodes = nodes;
        this.sections = sections;
        this.start = start;
    }

    node(index: number): Node | undefined {
        return this.nodes[index];
    }

    /** The table at `index`, where it is one. */
    table(index: number): Table | undefined {
        return this.node(index)?.table;
    }

    /** The members of the table `index`, in the order the file names them. */
    members(index: number): number[] {
        return [...(this.table(index)?.keys.values() ?? [])].sort((a, b) => a - b);
    }

    /**
     * What `path` names: each step a key of a table, or an index of an array or of an array of
     * tables, in decimal digits from 0 without a leading zero.
     */
    walk(path: readonly string[]): Walk {
        let at = 0;
        for (const [depth, step] of path.entries()) {
            const held = this.node(at);
            const table = held?.table;
            if (table !== undefined) {
                const child = table.keys.get(step);
                if (child === undefined) {
                    return { missing: at, depth };
                }
                at = child;
            } else {
                const index = /^(?:0|[1-9]\d*)$/u.test(step);
                const item = index ? held?.items[Number(step)] : undefined;
                if (item === undefined) {
                    const array = held?.shape === 'array' || held?.shape === 'tables';
                    return { blocked: at, mismatch: !index || !array };
                }
                at = item;
            }
        }
        return { found: at };
    }

    /**
     * The value the node `index` of `text` holds, where it is one this package reads: a string, a
     * boolean, an integer within 64 bits, or an array of them.
     */
    valueOf(text: string, index: number): TomlValue | undefined {
        const held = this.node(index);
        if (held === undefined || held.shape === 'table' || held.shape === 'tables') {
            return undefined;
        }
        if (held.shape === 'array') {
            const items = held.items.map((item) => this.valueOf(text, item));
            return items.every((item) => item !== undefined) ? TomlValue.list(items) : undefined;
        }
        return scalar(held.shape, text.slice(...held.value));
    }

    /** The key path of the node `index`, from the file's own table. */
    pathOf(index: number): string[] {
        const steps: string[] = [];
        for (
            let held = this.node(index);
            held?.parent !== undefined;
            held = this.node(held.parent)
        ) {
            steps.unshift(held.key);
        }
        return steps;
    }

    /**
     * The keys a header names the node `index` by: its key path without the index of an item of an
     * array of tables, which a header names by where it is written.
     */
    headerPath(index: number): string[] {
        const steps: string[] = [];
        for (
            let held = this.node(index);
            held?.parent !== undefined;
            held = this.node(held.parent)
        ) {
            if (this.node(held.parent)?.shape !== 'tables') {
                steps.unshift(held.key);
            }
        }
        return steps;
    }

    /** The keys from the table `owner` down to the table `index` within it. */
    keysFrom(owner: number, index: number): string[] {
        const steps: string[] = [];
        for (let at = index; at !== owner;) {
            const held = this.node(at);
            if (held === undefined) {
                break;
            }
            steps.unshift(held.key);
            at = held.parent ?? owner;
        }
        return steps;
    }

    /** Whether the node `index` is within the node `ancestor`, or is it. */
    within(index: number, ancestor: number): boolean {
        for (let at: number | undefined = index; at !== undefined; at = this.node(at)?.parent) {
            if (at === ancestor) {
                return true;
            }
        }
        return false;
    }

    /**
     * Where a header written for a table within the table `index` goes: after the last line of the
     * run of sections from its own, or from the first of its tables', on, each of them a section of
     * a table within it. A header written there opens a table within the same item of every array
     * of tables on its way.
     */
    regionEnd(index: number): number {
        const first = this.sections.findIndex((section) => this.within(section, index));
        let last = first;
        while (last >= 0 && this.within(this.sections[last + 1] ?? -1, index)) {
            last += 1;
        }
        const section = this.sections[last];
        return (section === undefined ? undefined : this.table(section)?.last) ?? this.start;
    }

    /**
     * Every value set in the file that is no table and no item of an array, in the order the file
     * sets them: its key path, and its value where it is one this package reads.
     */
    settings(text: string): [string[], TomlValue | undefined][] {
        const settings: [string[], TomlValue | undefined][] = [];
        for (const [index, held] of this.nodes.entries()) {
            const leaf = held.shape !== 'table' && held.shape !== 'tables';
            const item = held.parent !== undefined && this.node(held.parent)?.shape === 'array';
            if (leaf && !item) {
                settings.push([this.pathOf(index), this.valueOf(text, index)]);
            }
        }
        return settings;
    }

    /**
     * The ranges taking out the node `index` takes out: a setting's lines, a member of an array or
     * an inline table with what parts it from the next, or from the one before where it is the
     * last, and a table's section with every line and section of what it holds. In order, and none
     * touching another.
     */
    removal(index: number): [number, number][] {
        const ranges: [number, number][] = [];
        const members = new Map<number, Set<number>>();
        const stack = [index];
        for (let at = stack.pop(); at !== undefined; at = stack.pop()) {
            const held = this.node(at);
            if (held?.line !== undefined) {
                ranges.push(held.line);
            } else if (held?.member !== undefined) {
                const [container, member] = held.member;
                members.set(container, (members.get(container) ?? new Set()).add(member));
            } else if (held !== undefined) {
                const header = held.table?.header;
                if (header !== undefined && held.table !== undefined) {
                    ranges.push([header, held.table.last]);
                }
                stack.push(...(held.table?.keys.values() ?? []), ...held.items);
            }
        }
        for (const [container, taken] of members) {
            ranges.push(...this.takenMembers(container, taken));
        }
        return merged(ranges);
    }

    /**
     * The ranges taking out the members `taken` of the array or the inline table `container` takes
     * out: each with what parts it from the next member that stays, or from the one before where
     * none after stays, and all within the brackets where none stays.
     */
    takenMembers(container: number, taken: ReadonlySet<number>): [number, number][] {
        const held = this.node(container);
        if (held === undefined) {
            return [];
        }
        const staying = held.members.map((_, member) => member);
        const ranges: [number, number][] = [];
        const span = (member: number): [number, number] => held.members[member] ?? [0, 0];
        for (const member of [...taken].sort((a, b) => b - a)) {
            const at = staying.indexOf(member);
            if (at < 0) {
                continue;
            }
            const next = staying[at + 1];
            const before = staying[at - 1];
            if (next !== undefined) {
                ranges.push([span(member)[0], span(next)[0]]);
            } else if (before !== undefined) {
                ranges.push([span(before)[1], span(member)[1]]);
            } else {
                ranges.push([held.value[0] + 1, held.value[1] - 1]);
            }
            staying.splice(at, 1);
        }
        return ranges;
    }
}

/** `ranges` in order, those that overlap or touch made one. */
function merged(ranges: readonly [number, number][]): [number, number][] {
    const out: [number, number][] = [];
    for (const [start, end] of [...ranges].sort((a, b) => a[0] - b[0])) {
        const last = out.at(-1);
        if (last !== undefined && start <= last[1]) {
            last[1] = Math.max(last[1], end);
        } else {
            out.push([start, end]);
        }
    }
    return out;
}

/** The value a string or a bare value `written` holds, as `kind` writes it. */
function scalar(kind: Scalar, written: string): TomlValue | undefined {
    const quotes = kind === 'basic' || kind === 'literal' ? 1 : 3;
    // A string of several lines leaves out a line end straight after its opening quotes.
    const between = written.slice(quotes, written.length - quotes).replace(/^\r?\n/u, '');
    switch (kind) {
        case 'basic':
            return TomlValue.text(unescaped(written.slice(1, -1)));
        case 'multi_basic':
            return TomlValue.text(unescaped(joined(between)));
        case 'literal':
            return TomlValue.text(written.slice(1, -1));
        case 'multi_literal':
            return TomlValue.text(between);
        default:
            return bare(written);
    }
}

/** The value the bare value `word` holds, where it is a boolean or an integer within 64 bits. */
export function bare(word: string): TomlValue | undefined {
    if (word === 'true' || word === 'false') {
        return TomlValue.bool(word === 'true');
    }
    const number = integer(word);
    return number === undefined ? undefined : TomlValue.integer(number);
}

/**
 * The text of a basic string of several lines with each `\` that ends a line taken out, with the
 * white space and the line ends after it: an escaped `\` is passed whole, so the `\` after it is no
 * line's end.
 */
function joined(body: string): string {
    return body.replace(/\\(?:[ \t\r\n]+|[\s\S]?)/gu, (escape) =>
        /^\\[ \t\r\n]/u.test(escape) ? '' : escape,
    );
}
