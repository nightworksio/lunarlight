// Edits planned on a document by path, each as the bytes it replaces, as the Rust crate plans them.
//
// Each edit touches only the bytes it must: a new value replaces the old one's bytes and no others,
// a member that is added or taken out takes one comma and the space beside it, and a key that is
// renamed keeps its quotes. What is added is written in the document's own style, which `Style`
// reads from it. An edit that would make a text the document's limits refuse is refused instead,
// so every edit gives a text that reads again.

import { bytewise, lossy, utf8 } from '@nightworksio/lunarlight-bytes';

import type { ReadNode, Source } from './document.ts';
import { Edits } from './edits.ts';
import { JsonError, type Reason } from './error.ts';
import { NewValue } from './new.ts';
import { Limits, parse } from './parse.ts';
import { line, Style } from './style.ts';

/** A step of a path: a member's key, or an element's index. */
export type Step = string | number;

/** A number as JSON spells one, and nothing else. */
const NUMBER = /^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?$/;

/** What an edit is planned on: a document's source, and the style read from it. */
export class Planner {
    readonly #source: Source;
    readonly #style: Style;

    constructor(source: Source, style: Style) {
        this.#source = source;
        this.#style = style;
    }

    /** As `Document.set`. */
    set(path: readonly Step[], value: NewValue): Edits {
        const node = this.#resolve(path);
        const [start, end] = node.span;
        this.#check(value, node.path.length, start);
        const edits = new Edits();
        if (same(node, value)) {
            return edits;
        }
        const held = NewValue.held(value);
        if (node.kind === 'string' && held.kind === 'string') {
            edits.replace(start + 1, end - 1, this.#style.escape(held.text));
        } else {
            edits.replace(start, end, this.#style.spell(value, this.#lead(node)));
        }
        return this.#bounded(edits);
    }

    /** As `Document.put`. */
    put(path: readonly Step[], value: NewValue): Edits {
        let node = this.#source.root;
        for (const [taken, step] of path.entries()) {
            const [next, wrong] = stepInto(node, step);
            if (next !== undefined) {
                node = next;
                continue;
            }
            const at = node.span[0];
            const rest = path.slice(taken + 1);
            if (wrong !== 'no_path' || typeof step !== 'string') {
                throw this.#error(wrong, at);
            }
            const keys = rest.filter((key) => typeof key === 'string');
            if (keys.length < rest.length) {
                throw this.#error('no_path', at);
            }
            this.#check(value, node.path.length + 1 + keys.length, at);
            return this.#add(node, ordered(node, step), step, (lead) =>
                this.#style.chain(keys, value, lead),
            );
        }
        return this.set(path, value);
    }

    /** As `Document.insert`. */
    insert(path: readonly Step[], key: string, value: NewValue): Edits {
        const object = this.#object(path, key);
        return this.#insertInto(object, ordered(object, key), key, value);
    }

    /** As `Document.insertAt`. */
    insertAt(path: readonly Step[], index: number, key: string, value: NewValue): Edits {
        if (!Number.isInteger(index) || index < 0) {
            throw new RangeError(`${index} is no place among the members of an object`);
        }
        const object = this.#object(path, key);
        if (index > object.children.length) {
            throw this.#error('no_path', object.span[0]);
        }
        return this.#insertInto(object, index, key, value);
    }

    /** As `Document.remove`. */
    remove(path: readonly Step[]): Edits {
        const node = this.#resolve(path);
        const parent = path.length === 0 ? undefined : this.#resolve(path.slice(0, -1));
        if (parent === undefined) {
            throw this.#error('no_path', node.span[0]);
        }
        const slots = parent.children;
        const removed = (child: ReadNode): boolean =>
            node.key === undefined ? child === node : child.key?.name === node.key.name;
        const open = parent.span[0] + 1;
        const edits = new Edits();
        for (const { first, past, from, to } of runs(slots, removed)) {
            const after = slots[past];
            if (first === 0) {
                edits.replace(
                    after === undefined ? open : from.start(),
                    after?.start() ?? to.span[1],
                    '',
                );
            } else {
                edits.replace(from.gap - 1, after === undefined ? to.span[1] : after.gap - 1, '');
            }
        }
        return edits;
    }

    /** As `Document.rename`. */
    rename(path: readonly Step[], key: string): Edits {
        const node = this.#resolve(path);
        const parent = path.length === 0 ? undefined : this.#resolve(path.slice(0, -1));
        const old = node.key;
        if (old === undefined || parent === undefined) {
            throw this.#error(parent === undefined ? 'no_path' : 'mismatch', node.span[0]);
        }
        const edits = new Edits();
        if (old.name === key) {
            return edits;
        }
        // The parent of a member is an object, whose every child has a key.
        for (const other of parent.children) {
            if (other === node || other.key === undefined) {
                continue;
            }
            if (other.key.name === key) {
                throw this.#error('key_exists', other.key.span[0]);
            }
            if (other.key.name === old.name) {
                throw this.#error('duplicate_key', other.key.span[0]);
            }
        }
        edits.replace(old.span[0] + 1, old.span[1] - 1, this.#style.escape(key));
        return this.#bounded(edits);
    }

    /** The value `path` names. */
    #resolve(path: readonly Step[]): ReadNode {
        let node = this.#source.root;
        for (const step of path) {
            const [next, wrong] = stepInto(node, step);
            if (next === undefined) {
                throw this.#error(wrong, node.span[0]);
            }
            node = next;
        }
        return node;
    }

    /** The object `path` names, which has no member of `key`. */
    #object(path: readonly Step[], key: string): ReadNode {
        const node = this.#resolve(path);
        if (node.kind !== 'object') {
            throw this.#error('mismatch', node.span[0]);
        }
        const [member] = stepInto(node, key);
        if (member !== undefined) {
            throw this.#error('key_exists', member.start());
        }
        return node;
    }

    /** Adds a member of `key` and `value` at `index` of `object`. */
    #insertInto(object: ReadNode, index: number, key: string, value: NewValue): Edits {
        this.#check(value, object.path.length + 1, object.span[0]);
        return this.#add(object, index, key, (lead) => this.#style.spell(value, lead));
    }

    /**
     * Adds a member of `key` at `index` of `object`, whose value `write` writes where the space
     * before the member is the lead it is given.
     */
    #add(object: ReadNode, index: number, key: string, write: (lead: string) => string): Edits {
        const style = this.#style;
        const member = (lead: string): string => style.quote(key) + style.colon + write(lead);
        const slots = object.children;
        const [start, end] = object.span;
        const edits = new Edits();
        const [first] = slots;
        const last = slots.at(-1);
        if (first === undefined || last === undefined) {
            const lead = this.#lead(object);
            const inside = style.inside(lead);
            edits.replace(start + 1, end - 1, inside + member(inside) + style.end(lead));
            return this.#bounded(edits);
        }
        const [after, before] = this.#separator(slots, first, index);
        const next = slots[index];
        if (next === undefined) {
            edits.replace(last.span[1], last.span[1], `${after},${before}${member(before)}`);
        } else if (index === 0) {
            const lead = line(this.#slice(first.gap, first.start()));
            edits.replace(first.start(), first.start(), `${member(lead)}${after},${before}`);
        } else {
            edits.replace(next.gap, next.gap, `${before}${member(before)}${after},`);
        }
        return this.#bounded(edits);
    }

    /**
     * The space after and before the comma nearest `index` among `slots`, each from its last line
     * on. Where there is no comma, there is none after, and the space before is that after the
     * opening bracket, or, where that is on one line, what follows the document's first comma on
     * one line.
     */
    #separator(slots: readonly ReadNode[], first: ReadNode, index: number): [string, string] {
        const at = Math.min(Math.max(index, 1), Math.max(slots.length - 1, 1));
        const [previous, next] = [slots[at - 1], slots[at]];
        if (previous !== undefined && next !== undefined) {
            return [
                line(this.#slice(previous.span[1], next.gap - 1)),
                line(this.#slice(next.gap, next.start())),
            ];
        }
        const before = line(this.#slice(first.gap, first.start()));
        const { comma } = this.#style;
        return ['', comma !== undefined && !before.includes('\n') ? comma : before];
    }

    /**
     * What is before the member or element whose value is `node`, from its last line on. For the
     * document's own value, which has none, the document's line end, or nothing where it is one
     * line.
     */
    #lead(node: ReadNode): string {
        if (node.path.length === 0) {
            return this.#style.lead;
        }
        return line(this.#slice(node.gap, node.start()));
    }

    /**
     * Refuses `value` where it is no JSON, or would nest deeper than the limits allow with
     * `around` arrays and objects around it.
     *
     * A raw value is read as a document of its own, with the room in depth its place leaves, and
     * must be one value with nothing around it, not even space: what is added is laid out by this
     * document, and a raw value's inside is the only layout it keeps.
     */
    #check(value: NewValue, around: number, at: number): void {
        const { depth, spelled, raw } = measure(value);
        if (!spelled) {
            throw this.#error('spelling', at);
        }
        const { limits } = this.#source;
        const limit = limits.mostDepth();
        if (around + depth > limit) {
            throw this.#error('too_deep', at, limit);
        }
        for (const [text, inner] of raw) {
            // The check above holds `around + inner` within the limit, since a raw value is within
            // `inner` of the arrays and objects the value has.
            const room = new Limits(limits.mostBytes(), limit - (around + inner));
            try {
                if (parse(text, room).root().span.join() === `0,${utf8(text).length}`) {
                    continue;
                }
            } catch (refused) {
                if (refused instanceof JsonError && refused.kind === 'too_deep') {
                    throw this.#error('too_deep', at, limit);
                }
                if (refused instanceof JsonError && refused.kind === 'too_large') {
                    throw this.#error('too_large', at, limits.mostBytes());
                }
            }
            throw this.#error('spelling', at);
        }
    }

    /** `edits`, unless they make the text longer than the limits allow. */
    #bounded(edits: Edits): Edits {
        const limit = this.#source.limits.mostBytes();
        const [first] = edits.replacements();
        // Only a replacement makes a text longer, so one that is too long has a first.
        if (first !== undefined && edits.lengthAfter(this.#source.bytes.length) > limit) {
            throw this.#error('too_large', first.range[0], limit);
        }
        return edits;
    }

    #slice(from: number, to: number): string {
        return lossy(this.#source.bytes.subarray(from, to));
    }

    #error(kind: Reason, at: number, limit = 0): JsonError {
        return new JsonError(kind, this.#source.bytes, at, limit);
    }
}

/** The value one `step` into `node`, or what is wrong with the step. */
function stepInto(
    node: ReadNode,
    step: Step,
): readonly [ReadNode, undefined] | readonly [undefined, Reason] {
    const kind = typeof step === 'string' ? 'object' : 'array';
    if (node.kind !== kind) {
        return [undefined, 'mismatch'];
    }
    // Of two members with one key, the path names the last, as the readers that keep one do.
    const found =
        typeof step === 'string'
            ? node.children.findLast((child) => child.key?.name === step)
            : node.children[step];
    return found === undefined ? [undefined, 'no_path'] : [found, undefined];
}

/**
 * Where a member of `key` goes among those of `object`: where it belongs when there are more than
 * one and their keys are in order, and otherwise after the last. Keys are in order as their UTF-8
 * is, as the Rust crate orders them.
 */
function ordered(object: ReadNode, key: string): number {
    const keys = object.children.map((child) => utf8(child.name()));
    let sorted = true;
    let previous: Uint8Array | undefined;
    for (const one of keys) {
        if (previous !== undefined && bytewise(previous, one) > 0) {
            sorted = false;
        }
        previous = one;
    }
    if (keys.length < 2 || !sorted) {
        return keys.length;
    }
    // The key is none of theirs, so its place among them sorted is the count of those before it.
    const written = utf8(key);
    return [...keys, written].sort(bytewise).indexOf(written);
}

/** Whether `node` already says what `value` says. */
function same(node: ReadNode, value: NewValue): boolean {
    const held = NewValue.held(value);
    switch (held.kind) {
        case 'null':
            return node.kind === 'null';
        case 'bool':
            // A value says `true` or `false` only where it is one.
            return node.said === held.value;
        case 'number':
        case 'string':
            return node.kind === held.kind && node.said === held.text;
        default:
            return false;
    }
}

/** Each run of `true` in `marks`, as its first and last index. */
function runs<T>(items: readonly T[], marked: (item: T) => boolean): Run<T>[] {
    const found: Run<T>[] = [];
    items.forEach((item, index) => {
        const last = found.at(-1);
        if (marked(item) && last?.past === index) {
            last.past = index + 1;
            last.to = item;
        } else if (marked(item)) {
            found.push({ first: index, past: index + 1, from: item, to: item });
        }
    });
    return found;
}

/** A run of items next to each other: where it starts and ends, and its first and last item. */
interface Run<T> {
    readonly first: number;
    past: number;
    readonly from: T;
    to: T;
}

/**
 * How deep `value` nests, whether each of its numbers is spelled as JSON spells one, and the raw
 * values in it, each with how many arrays and objects of it are around it.
 *
 * The value is the caller's, and may nest as deep as it likes, so it is walked with a list of what
 * is left rather than a call for each level.
 */
function measure(value: NewValue): {
    depth: number;
    spelled: boolean;
    raw: [string, number][];
} {
    const measured = { depth: 0, spelled: true, raw: [] as [string, number][] };
    const pending: [NewValue, number][] = [[value, 0]];
    for (let next = pending.pop(); next !== undefined; next = pending.pop()) {
        const [one, depth] = next;
        const held = NewValue.held(one);
        if (held.kind === 'number') {
            measured.spelled &&= NUMBER.test(held.text);
        } else if (held.kind === 'raw') {
            measured.raw.push([held.text, depth]);
        } else if (held.kind === 'array' || held.kind === 'object') {
            measured.depth = Math.max(measured.depth, depth + 1);
            const inner = held.kind === 'array' ? held.items : held.members.map(([, item]) => item);
            pending.push(...inner.map((item): [NewValue, number] => [item, depth + 1]));
        }
    }
    return measured;
}
