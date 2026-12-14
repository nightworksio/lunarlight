// Where a path leads in a TOML file's structure, what a node holds and is called, and which
// characters go with it when it is taken out, as the Rust crate's document walks it.

import { unescaped } from './toml.ts';
import { type Node, type Scalar, type Table, type Walk, nodeAt, tableAt } from './toml-document.ts';
import { integer, TomlValue } from './toml-value.ts';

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

    /** The node at `index`. @throws {RangeError} as {@link nodeAt} says */
    node(index: number): Node {
        return nodeAt(this.nodes, index);
    }

    /** The table at `index`, where it is one. */
    table(index: number): Table | undefined {
        return this.node(index).table;
    }

    /** The table at `index`, which is one. @throws {RangeError} as {@link tableAt} says */
    tableAt(index: number): Table {
        return tableAt(this.nodes, index);
    }

    /**
     * The table, the array or the array of tables `index` is in.
     *
     * @throws {RangeError} for the file's own table, which is in none
     */
    parentOf(index: number): number {
        const { parent } = this.node(index);
        if (parent === undefined) {
            throw new RangeError("the TOML file's own table is in none");
        }
        return parent;
    }

    /** The members of the table `index`, in the order the file names them. */
    members(index: number): number[] {
        return [...this.tableAt(index).keys.values()].sort((a, b) => a - b);
    }

    /**
     * What `path` names: each step a key of a table, or an index of an array or of an array of
     * tables, in decimal digits from 0 without a leading zero.
     */
    walk(path: readonly string[]): Walk {
        let at = 0;
        for (const [depth, step] of path.entries()) {
            const held = this.node(at);
            const { table } = held;
            if (table !== undefined) {
                const child = table.keys.get(step);
                if (child === undefined) {
                    return { missing: at, depth };
                }
                at = child;
            } else {
                const index = /^(?:0|[1-9]\d*)$/u.test(step);
                const item = index ? held.items[Number(step)] : undefined;
                if (item === undefined) {
                    const array = held.shape === 'array' || held.shape === 'tables';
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
        if (held.shape === 'table' || held.shape === 'tables') {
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
            held.parent !== undefined;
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
            held.parent !== undefined;
            held = this.node(held.parent)
        ) {
            if (this.node(held.parent).shape !== 'tables') {
                steps.unshift(held.key);
            }
        }
        return steps;
    }

    /** The keys from the table `owner` down to the table `index` within it. */
    keysFrom(owner: number, index: number): string[] {
        // The path to a table within `owner` starts with the path to `owner`.
        return this.pathOf(index).slice(this.pathOf(owner).length);
    }

    /** Whether the node `index` is within the node `ancestor`, or is it. */
    within(index: number, ancestor: number): boolean {
        for (let at: number | undefined = index; at !== undefined; at = this.node(at).parent) {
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
        let end = this.start;
        let inside = false;
        for (const section of this.sections) {
            if (this.within(section, index)) {
                end = this.tableAt(section).last;
                inside = true;
            } else if (inside) {
                break;
            }
        }
        return end;
    }

    /**
     * Every value set in the file that is no table and no item of an array, in the order the file
     * sets them: its key path, and its value where it is one this package reads.
     */
    settings(text: string): [string[], TomlValue | undefined][] {
        const settings: [string[], TomlValue | undefined][] = [];
        for (const [index, held] of this.nodes.entries()) {
            const leaf = held.shape !== 'table' && held.shape !== 'tables';
            const item = held.parent !== undefined && this.node(held.parent).shape === 'array';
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
            if (held.line !== undefined) {
                ranges.push(held.line);
            } else if (held.member !== undefined) {
                const [container, member] = held.member;
                members.set(container, (members.get(container) ?? new Set()).add(member));
            } else {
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
        // The spans of the members that stay. They are taken from the last back, so those before
        // the one taken are where they were.
        const staying = [...held.members];
        const ranges: [number, number][] = [];
        for (const [member, span] of [...held.members.entries()].reverse()) {
            if (!taken.has(member)) {
                continue;
            }
            const next = staying[member + 1];
            const before = staying[member - 1];
            if (next !== undefined) {
                ranges.push([span[0], next[0]]);
            } else if (before !== undefined) {
                ranges.push([before[1], span[1]]);
            } else {
                ranges.push([held.value[0] + 1, held.value[1] - 1]);
            }
            staying.splice(member, 1);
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
