// Edits planned by path, each as the bytes it replaces, as the Rust crate plans them.
//
// Each edit touches only the bytes it must: a new value replaces the old one's bytes and no others,
// a member that is added or taken out takes one comma and the space beside it, and a key that is
// renamed keeps its quotes. What is added is written in the text's own style, which `Style` reads
// from it. An edit that would make a text the limits refuse is refused instead, so every edit gives
// a text that reads again.
//
// A `Document` and a `Session` make the same edits, one on a text as it was read and one on a text
// as the edits before left it. So what an edit does is said once, here: the document answers the
// bytes it replaces, and the session makes it.

import { utf8 } from '@nightworksio/lunarlight-bytes';

import { Edits } from './edits.ts';
import { JsonError, type Reason } from './error.ts';
import type { Extent } from './extent.ts';
import {
    END,
    GAP,
    INNER,
    KEY,
    type Live,
    type Member,
    place,
    ROOM,
    type Value,
    written,
} from './live.ts';
import { NewValue } from './new.ts';
import { Limits, parse } from './parse.ts';
import { line, type Style } from './style.ts';

/** A step of a path: a member's key, or an element's index. */
export type Step = string | number;

/** A number as JSON spells one, and nothing else. */
const NUMBER = /^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?$/;

/** An edit: the bytes it replaces of the text it is planned on, and what makes it in that text. */
export interface Planned {
    readonly edits: Edits;
    readonly make: () => void;
}

/** What an edit writes: `text` in place of `width` bytes, `skip` bytes after the text `ahead`. */
interface Written {
    readonly ahead: Extent;
    readonly skip: number;
    readonly width: number;
    readonly text: string;
}

/** What plans each edit of a text that is edited in place, and makes none until it is asked to. */
export class Planner {
    readonly #live: Live;

    constructor(live: Live) {
        this.#live = live;
    }

    /** As `Document.set`. */
    set(path: readonly Step[], value: NewValue): Planned {
        const live = this.#live;
        const at = this.#resolve(path);
        this.#check(value, path.length, at);
        if (same(at, value)) {
            return nothing();
        }
        const held = NewValue.held(value);
        const style = live.style();
        const ahead = live.before(at, INNER);
        const width = live.width(at);
        if (at.inner.kind === 'string' && held.kind === 'string') {
            const text = style.escape(held.text);
            // What replaces the inside of a string leaves its two quotes.
            return this.#planned({ ahead, skip: 1, width: width - 2, text }, () => {
                live.fill(at, text);
            });
        }
        const text = style.spell(value, lead(style, path, at), live.limits.mostBytes());
        return this.#planned({ ahead, skip: 0, width, text }, () => {
            live.write(at, text);
        });
    }

    /** As `Document.put`. */
    put(path: readonly Step[], value: NewValue): Planned {
        let at = this.#live.root;
        for (const [taken, step] of path.entries()) {
            const [next, wrong] = this.#stepInto(at, step);
            if (next !== undefined) {
                at = next;
                continue;
            }
            const rest = path.slice(taken + 1);
            const keys = rest.filter((key) => typeof key === 'string');
            if (wrong !== 'no_path' || typeof step !== 'string' || keys.length < rest.length) {
                throw this.#refused(wrong, at);
            }
            this.#check(value, taken + 1 + keys.length, at);
            const index = this.#live.ordered(at, step);
            return this.#add(
                { path: path.slice(0, taken), object: at, index },
                step,
                (style, before) => style.chain(keys, value, before, this.#live.limits.mostBytes()),
            );
        }
        return this.set(path, value);
    }

    /** As `Document.insert`. */
    insert(path: readonly Step[], key: string, value: NewValue): Planned {
        const object = this.#object(path, key);
        return this.#insertInto(
            { path, object, index: this.#live.ordered(object, key) },
            key,
            value,
        );
    }

    /** As `Document.insertAt`. */
    insertAt(path: readonly Step[], index: number, key: string, value: NewValue): Planned {
        if (!Number.isInteger(index) || index < 0) {
            throw new RangeError(`${index} is no place among the members of an object`);
        }
        const object = this.#object(path, key);
        if (index > this.#live.count(object)) {
            throw this.#refused('no_path', object);
        }
        return this.#insertInto({ path, object, index }, key, value);
    }

    /** As `Document.remove`. */
    remove(path: readonly Step[]): Planned {
        const live = this.#live;
        const at = this.#resolve(path);
        const step = path.at(-1);
        if (step === undefined) {
            throw this.#refused('no_path', at);
        }
        const holder = this.#resolve(path.slice(0, -1));
        // Every member of the key goes, and one element.
        const gone = [...(holder.inner.names.get(at.name) ?? [at])];
        return {
            edits: this.#taken(holder, gone),
            make: () => {
                for (const value of gone) {
                    live.remove(holder, value);
                }
            },
        };
    }

    /** As `Document.rename`. */
    rename(path: readonly Step[], key: string): Planned {
        const live = this.#live;
        const at = this.#resolve(path);
        const old = path.at(-1);
        if (typeof old !== 'string') {
            throw this.#refused(old === undefined ? 'no_path' : 'mismatch', at);
        }
        if (old === key) {
            return nothing();
        }
        const object = this.#resolve(path.slice(0, -1));
        const { names } = object.inner;
        const [wrong] = [old, key]
            .flatMap((name) => names.get(name) ?? [])
            .filter((other) => other !== at)
            .sort((one, other) => place(one) - place(other));
        if (wrong !== undefined) {
            const kind = wrong.name === old ? 'duplicate_key' : 'key_exists';
            throw live.refused(kind, live.before(wrong, KEY));
        }
        const text = live.style().escape(key);
        const ahead = live.before(at, KEY);
        return this.#planned({ ahead, skip: 1, width: at.key.bytes - 2, text }, () => {
            live.rename(object, at, text);
        });
    }

    /** The value one `step` into `at`, or what is wrong with the step. */
    #stepInto(at: Value, step: Step): readonly [Value, undefined] | readonly [undefined, Reason] {
        const { kind, names } = at.inner;
        if (kind !== (typeof step === 'string' ? 'object' : 'array')) {
            return [undefined, 'mismatch'];
        }
        // Of two members with one key, the path names the last, as the readers that keep one do.
        const found = typeof step === 'string' ? names.get(step)?.at(-1) : this.#live.nth(at, step);
        return found === undefined ? [undefined, 'no_path'] : [found, undefined];
    }

    /** The value `path` names. */
    #resolve(path: readonly Step[]): Value {
        let at = this.#live.root;
        for (const step of path) {
            const [next, wrong] = this.#stepInto(at, step);
            if (next === undefined) {
                throw this.#refused(wrong, at);
            }
            at = next;
        }
        return at;
    }

    /** The object `path` names, which has no member of `key`. */
    #object(path: readonly Step[], key: string): Value {
        const at = this.#resolve(path);
        if (at.inner.kind !== 'object') {
            throw this.#refused('mismatch', at);
        }
        const [member] = this.#stepInto(at, key);
        if (member !== undefined) {
            throw this.#live.refused('key_exists', this.#live.before(member, KEY));
        }
        return at;
    }

    /** The bytes taken out with `gone`, values of `holder` in the order they are written. */
    #taken(holder: Value, gone: readonly Value[]): Edits {
        const live = this.#live;
        const all = gone.length === live.count(holder);
        const ranges: [number, number][] = [];
        for (const [before, value] of gone.entries()) {
            const [start, end] = this.#range(holder, value, place(value) === before, all);
            const last = ranges.at(-1);
            if (last?.[1] === start) {
                last[1] = end;
            } else {
                ranges.push([start, end]);
            }
        }
        const edits = new Edits();
        for (const [start, end] of ranges) {
            edits.replace(start, end, '');
        }
        return edits;
    }

    /**
     * The bytes `value` of `holder` takes with it when it goes, where it is `first` of those that
     * go to have none before it that stays, and `all` its values go.
     */
    #range(holder: Value, value: Value, first: boolean, all: boolean): [number, number] {
        const live = this.#live;
        const index = place(value);
        // One with none before it that stays takes the comma after it, and any other the one
        // before it.
        const [parts, comma] = first ? [KEY, 0] : [GAP, 1];
        const next = live.nth(holder, index + 1);
        // Where none stays, the space after the bracket goes too.
        const start = live.before(value, all && index === 0 ? GAP : parts).bytes - comma;
        if (next === undefined) {
            return [start, live.before(value, END).bytes];
        }
        return [start, live.before(next, parts).bytes - comma];
    }

    /** Adds a member of `key` and `value` at `at`. */
    #insertInto(at: Place, key: string, value: NewValue): Planned {
        this.#check(value, at.path.length + 1, at.object);
        const most = this.#live.limits.mostBytes();
        return this.#add(at, key, (style, before) => style.spell(value, before, most));
    }

    /**
     * Adds a member of `key` at `at`, whose value `write` writes where the space before the member
     * is the text it is given.
     */
    #add(
        { path, object, index }: Place,
        key: string,
        write: (style: Style, before: string) => string,
    ): Planned {
        const live = this.#live;
        const style = live.style();
        const member = (before: string): Member => ({
            key: style.quote(key),
            colon: style.colon,
            value: write(style, before),
        });
        const first = live.nth(object, 0);
        if (first === undefined) {
            const outer = lead(style, path, object);
            const space = style.inside(outer);
            const added = { member: member(space), space, trail: style.end(outer) };
            const text = space + written(added.member) + added.trail;
            const width = live.width(object) - 2;
            const ahead = live.before(object, INNER);
            return this.#planned({ ahead, skip: 1, width, text }, () => {
                live.insert(object, index, added);
            });
        }
        const [trail, space] = this.#separator(style, object, first, index);
        const next = live.nth(object, index);
        // The first member takes the space that is before the one it goes before.
        const added = {
            member: member(index === 0 ? line(first.gap.text()) : space),
            space,
            trail,
        };
        const it = written(added.member);
        const [ahead, text] = spot(live, object, next, index, [trail, it, space]);
        return this.#planned({ ahead, skip: 0, width: 0, text }, () => {
            live.insert(object, index, added);
        });
    }

    /**
     * The space after and before the comma nearest `index` in `object`, each from its last line on.
     * Where there is no comma, there is none after, and the space before is that after the opening
     * bracket, or, where that is on one line, what follows the text's first comma on one line.
     */
    #separator(style: Style, object: Value, first: Value, index: number): [string, string] {
        const live = this.#live;
        const next = live.nth(object, Math.min(Math.max(index, 1), live.count(object) - 1));
        if (next !== undefined && next !== first) {
            return [line(next.trail.text()), line(next.gap.text())];
        }
        const space = line(first.gap.text());
        return ['', first.gap.newline ? space : (style.comma ?? space)];
    }

    /**
     * Refuses `value` where it is no JSON, or would nest deeper than the limits allow with
     * `around` arrays and objects around it.
     *
     * A raw value is read as a document of its own, with the room in depth its place leaves, and
     * must be one value with nothing around it, not even space: what is added is laid out by this
     * document, and a raw value's inside is the only layout it keeps.
     */
    #check(value: NewValue, around: number, at: Value): void {
        const { depth, spelled, raw } = measure(value);
        if (!spelled) {
            throw this.#refused('spelling', at);
        }
        const { limits } = this.#live;
        const limit = limits.mostDepth();
        if (around + depth > limit) {
            throw this.#refused('too_deep', at, limit);
        }
        for (const [text, inner] of raw) {
            // The check above holds `around + inner` within the limit, since a raw value is within
            // `inner` of the arrays and objects the value has.
            const room = new Limits(limits.mostBytes(), limit - (around + inner));
            try {
                if (parse(text, room).root().span.join() === `0,${utf8(text).length}`) {
                    continue;
                }
            } catch (error_) {
                if (error_ instanceof JsonError && error_.kind === 'too_deep') {
                    throw this.#refused('too_deep', at, limit);
                }
                if (error_ instanceof JsonError && error_.kind === 'too_large') {
                    throw this.#refused('too_large', at, limits.mostBytes());
                }
            }
            throw this.#refused('spelling', at);
        }
    }

    /** The edit that makes `written`, unless it makes the text longer than the limits allow. */
    #planned({ ahead, skip, width, text }: Written, make: () => void): Planned {
        const limit = this.#live.limits.mostBytes();
        const start = ahead.bytes + skip;
        const edits = new Edits();
        edits.replace(start, start + width, text);
        if (edits.lengthAfter(this.#live.size) > limit) {
            throw this.#live.refused('too_large', ahead, limit, skip);
        }
        return { edits, make };
    }

    #refused(kind: Reason, at: Value, limit = 0): JsonError {
        return this.#live.refused(kind, this.#live.before(at, INNER), limit);
    }
}

/** Where a member is to go: at `index` of `object`, which `path` names. */
interface Place {
    readonly path: readonly Step[];
    readonly object: Value;
    readonly index: number;
}

/**
 * Where a member written `it` goes among the values of `object`: before `next`, the one at
 * `index`, or after the last where there is none. With the text it goes in, `trail` and `space`
 * around it.
 */
function spot(
    live: Live,
    object: Value,
    next: Value | undefined,
    index: number,
    [trail, it, space]: [string, string, string],
): [Extent, string] {
    if (next === undefined) {
        return [live.before(object, ROOM), `${trail},${space}${it}`];
    }
    if (index === 0) {
        return [live.before(next, KEY), `${it}${trail},${space}`];
    }
    return [live.before(next, GAP), `${space}${it}${trail},`];
}

/** The edit that changes nothing. */
function nothing(): Planned {
    return { edits: new Edits(), make: () => undefined };
}

/**
 * What is before the member or element `at`, which `path` names, from its last line on. For the
 * text's own value, which has none, the text's line end, or nothing where it is one line.
 */
function lead(style: Style, path: readonly Step[], at: Value): string {
    return path.length === 0 ? style.lead : line(at.gap.text());
}

/** Whether `at` already says what `value` says. */
function same({ inner }: Value, value: NewValue): boolean {
    const held = NewValue.held(value);
    switch (held.kind) {
        case 'null':
            return inner.kind === 'null';
        case 'bool':
            // A value says `true` or `false` only where it is one.
            return inner.said === held.value;
        case 'number':
        case 'string':
            return inner.kind === held.kind && inner.said === held.text;
        default:
            return false;
    }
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
            for (const item of inner) {
                pending.push([item, depth + 1]);
            }
        }
    }
    return measured;
}
