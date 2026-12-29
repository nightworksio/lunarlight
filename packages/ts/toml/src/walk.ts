// Where a path leads in a TOML file's structure, what a node holds and is called, and which
// characters go with it when it is taken out, as the Rust crate's document walks it.

import { isWhole } from '@nightworksio/lunarlight-bytes';

import { unescaped } from './place.ts';
import {
    MOST_DEPTH,
    type Node,
    type Scalar,
    type Table,
    type Walk,
    nodeAt,
    tableAt,
} from './document.ts';
import { integer, TomlValue } from './value.ts';

/** A TOML file's structure, read. */
export class Document {
    /** Every table and value, the file's own table first and each other in the order it is named. */
    readonly nodes: readonly Node[];
    /**
     * The tables a header opens, each with where its header's line starts, in the order the headers
     * are written.
     */
    readonly sections: readonly (readonly [table: number, line: number])[];
    /** Where the file starts after a byte order mark. */
    readonly start: number;

    constructor(
        nodes: readonly Node[],
        sections: readonly (readonly [table: number, line: number])[],
        start: number,
    ) {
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
        // A member is made where the file first names it, after every member named before it.
        return [...this.tableAt(index).keys.values()];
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
                const index = isWhole(step);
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
     * boolean, an integer within 64 bits, an array of them, or a table of them, its keys in the
     * order the file names them; an array of tables is a list of its items. Nothing where it holds
     * a value of another type anywhere within it, or where its tables and arrays nest more than
     * `MOST_DEPTH` deep: a value is held as deep as it nests, and a header may name a table as many
     * keys deep as the file has characters.
     */
    valueOf(text: string, index: number, depth = 0): TomlValue | undefined {
        const held = this.node(index);
        if (held.shape !== 'table' && held.shape !== 'tables' && held.shape !== 'array') {
            return scalar(held.shape, text.slice(...held.value));
        }
        if (depth >= MOST_DEPTH) {
            return undefined;
        }
        if (held.shape === 'table') {
            const entries: [string, TomlValue][] = [];
            // Each member is held by its key, in the order the file first names it.
            for (const [key, member] of this.tableAt(index).keys) {
                const value = this.valueOf(text, member, depth + 1);
                if (value === undefined) {
                    return undefined;
                }
                entries.push([key, value]);
            }
            return TomlValue.table(entries);
        }
        const items = held.items.map((item) => this.valueOf(text, item, depth + 1));
        return items.every((item) => item !== undefined) ? TomlValue.list(items) : undefined;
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
        for (const [section] of this.sections) {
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
     * The ranges of every section of a table within the table `index`, a header's or an item, its
     * own among them: each run of them the file writes one after another, from the first header's
     * line to the last line that writes in the last, with the comments and the blank lines between
     * them. In the order the file writes them.
     */
    runs(index: number): [number, number][] {
        const runs: [number, number][] = [];
        // The run the last section went into, while the sections that follow it are within too.
        let open: [number, number] | undefined;
        for (const [section, line] of this.sections) {
            const table = this.tableAt(section);
            if (!this.within(section, index)) {
                open = undefined;
            } else if (open === undefined) {
                open = [line, table.last];
                runs.push(open);
            } else {
                open[1] = table.last;
            }
        }
        return runs;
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
     * The ranges taking out the nodes `indices` takes out: a setting's lines, a member of an array
     * or an inline table with what parts it from the next, or from the one before where it is the
     * last, and a table's section with every line and section of what it holds. In the order they
     * start.
     *
     * The nodes are taken out together, so that the members of one array or inline table taken all
     * at once leave its brackets with what was between them gone.
     */
    removal(indices: readonly number[]): [number, number][] {
        const ranges: [number, number][] = [];
        const members = new Map<number, Set<number>>();
        const stack = [...indices];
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
                for (const child of [...(held.table?.keys.values() ?? []), ...held.items]) {
                    stack.push(child);
                }
            }
        }
        for (const [container, taken] of members) {
            ranges.push(...this.takenMembers(container, taken));
        }
        return ranges.sort((one, other) => one[0] - other[0]);
    }

    /**
     * The ranges taking out the members `taken` of the array or the inline table `container` takes
     * out: each with what parts it from the next member that stays, or from the one before where
     * none after stays, and all within the brackets where none stays.
     */
    takenMembers(container: number, taken: ReadonlySet<number>): [number, number][] {
        const held = this.node(container);
        // The members are walked from the last back, keeping the span of the nearest after that
        // stays, so a member taken is parted from that one; where none after stays, from the one
        // just before it, taken or not, whose own range then reaches back further.
        const ranges: [number, number][] = [];
        let next: [number, number] | undefined;
        for (const [member, span] of [...held.members.entries()].reverse()) {
            if (!taken.has(member)) {
                next = span;
                continue;
            }
            const before = held.members[member - 1];
            if (next !== undefined) {
                ranges.push([span[0], next[0]]);
            } else if (before !== undefined) {
                ranges.push([before[1], span[1]]);
            } else {
                ranges.push([held.value[0] + 1, held.value[1] - 1]);
            }
        }
        return ranges;
    }
}

/** The value a string or a bare value `written` holds, as `kind` writes it. */
function scalar(kind: Scalar, written: string): TomlValue | undefined {
    // A string of several lines leaves out a line end straight after its opening quotes.
    const between = written.slice(3, -3).replace(/^\r?\n/u, '');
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
    return body.replace(/\\(?:([ \t\r\n]+)|.)/gsu, (escape: string, blank?: string) =>
        blank === undefined ? escape : '',
    );
}
