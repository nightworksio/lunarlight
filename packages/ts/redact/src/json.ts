// A value of JavaScript as an engine reads it, which is JSON, and back.
//
// Both engines, the module and the package's own, read JSON and nothing else, as the Rust crate
// does. So what JavaScript means beyond JSON is settled here, once for both: a value is read as
// `JSON.stringify` would write it, bytes and what leads back to itself become the marker, and what
// JSON has no way to write is left as it is. What an engine answers is then put back together with
// what JSON could not carry.
//
// What an engine does not read is not read here either: what is under a key that removes it, and
// what is in a list or an object `MOST_DEPTH` deep. So this reading is bounded as the engine's is,
// and a value of a few objects held in many places is refused here, before it is written out.

import { MOST_DEPTH, MOST_VALUES } from './engine.ts';
import { TooMany } from './error.ts';

/** A part of a value as it was given, beside what is handed to an engine for it. */
export type Held =
    /** A string, handed over without the halves of characters JSON cannot write. */
    | { readonly as: 'text'; readonly text: string; readonly sent: string }
    /** A value that stays what it is, unless it is under a key. */
    | { readonly as: 'kept'; readonly value: unknown; readonly sent: unknown }
    /**
     * Bytes, what leads back to itself, what a key removes and what is too deep: the marker, wherever
     * it is.
     */
    | { readonly as: 'marker'; readonly sent: object }
    | { readonly as: 'list'; readonly items: readonly Held[]; readonly sent: unknown[] }
    | {
          readonly as: 'fields';
          readonly fields: readonly (readonly [string, Held])[];
          readonly sent: object;
      };

/**
 * What stands in the place of a value that JSON cannot write and that a key's rule still has to
 * remove: an empty object, which no rule reads as anything but a value, and whose fields are none.
 * It is a list or an object to an engine, so one that is too deep counts as `overlong` there.
 */
const OPAQUE = Object.freeze({});

const MARKER: Held = { as: 'marker', sent: OPAQUE };

/** How far a value has been read. */
interface Reading {
    /** Whether a list or an object under the name is removed whole by a key's rule. */
    readonly keyed: (name: string) => boolean;
    /** The lists and objects the part being read is within, which it must not lead back to. */
    readonly within: Set<object>;
    /** How many values were read, the one being read included. */
    read: number;
}

/**
 * `value`, held, as `JSON.stringify` names it under `key`. `keyed` says whether a list or an object
 * under a name is removed whole by a key's rule.
 *
 * @throws {@link TooMany} where more than {@link MOST_VALUES} values would be read. Every value
 * counted here an engine counts too, so one refused here is one an engine refuses.
 */
export function held(value: unknown, keyed: (name: string) => boolean): Held {
    return part(value, 0, '', false, { keyed, within: new Set(), read: 1 });
}

/**
 * `value`, which has `depth` lists and objects around it, held. `removed` is whether a list or an
 * object here goes whole, by a key's rule.
 */
function part(
    value: unknown,
    depth: number,
    key: string,
    removed: boolean,
    reading: Reading,
): Held {
    if (typeof value === 'string') {
        return { as: 'text', text: value, sent: whole(value) };
    }
    if (typeof value !== 'object' || value === null) {
        return { as: 'kept', value, sent: standIn(value) };
    }
    if (ArrayBuffer.isView(value) || reading.within.has(value)) {
        return MARKER;
    }
    // `JSON.stringify` asks a `toJSON` once, and writes what it answers as it is. So a chain of them
    // is no deeper than one, and the depth is that of the value it stands in.
    if ('toJSON' in value && typeof value.toJSON === 'function') {
        reading.within.add(value);
        const told: unknown = Reflect.apply(value.toJSON, value, [key]);
        const inside = asTold(told, depth, removed, reading);
        reading.within.delete(value);
        return inside;
    }
    return container(value, depth, removed, reading);
}

/** What a `toJSON` answered, which is not asked again. */
function asTold(told: unknown, depth: number, removed: boolean, reading: Reading): Held {
    if (typeof told === 'string') {
        return { as: 'text', text: told, sent: whole(told) };
    }
    if (typeof told !== 'object' || told === null) {
        return { as: 'kept', value: told, sent: standIn(told) };
    }
    return ArrayBuffer.isView(told) || reading.within.has(told)
        ? MARKER
        : container(told, depth, removed, reading);
}

/** A list or an object, read unless a key removes it or it is too deep. */
function container(value: object, depth: number, removed: boolean, reading: Reading): Held {
    if (removed || depth >= MOST_DEPTH) {
        return MARKER;
    }
    reading.within.add(value);
    const inside = Array.isArray(value)
        ? items(value, depth + 1, reading)
        : named(value, depth + 1, reading);
    reading.within.delete(value);
    return inside;
}

function items(list: readonly unknown[], depth: number, reading: Reading): Held {
    // `map` passes over a hole, which stays one in the answer, and JSON writes one as null.
    const items = list.map((item: unknown, index) => {
        another(reading);
        return part(item, depth, String(index), false, reading);
    });
    const holes: readonly (Held | undefined)[] = items;
    return { as: 'list', items, sent: Array.from(holes, (item) => item?.sent ?? null) };
}

function named(object: object, depth: number, reading: Reading): Held {
    const given = Object.entries(object);
    // Two names with halves of characters can be written the same, and are then one field to an
    // engine: the last. Which value an earlier one had cannot be said, so it is the marker, unread.
    const last = new Map(given.map(([name], at) => [whole(name), at]));
    const fields = given.map(([name, inner], at) => {
        const sent = whole(name);
        if (last.get(sent) !== at) {
            return [name, MARKER] as const;
        }
        const removed = reading.keyed(sent);
        if (!removed) {
            another(reading);
        }
        return [name, part(inner, depth, name, removed, reading)] as const;
    });
    // Not by assigning each, which would make `__proto__` something else than a name.
    const sent = Object.fromEntries(fields.map(([name, inner]) => [whole(name), inner.sent]));
    return { as: 'fields', fields, sent };
}

/** Counts the next value that is read, and refuses it where it is one more than is read. */
function another(reading: Reading): void {
    if (reading.read === MOST_VALUES) {
        throw new TooMany();
    }
    reading.read++;
}

/**
 * What an engine is handed for a value that is no string, list or object. Under a key a number is
 * judged by whether it is a count, which is to say not below zero, and everything else by how it is
 * written: `true`, `false` and `null` the same in JSON, and the rest as no count, result or path.
 */
function standIn(value: unknown): unknown {
    switch (typeof value) {
        case 'number':
            if (Number.isFinite(value)) {
                return value;
            }
            return value > 0 ? 1 : -1;
        case 'bigint':
            return value >= 0n ? 1 : -1;
        case 'boolean':
            return value;
        default:
            return value === null ? null : OPAQUE;
    }
}

/**
 * An engine's answer `out` for `given`, with what JSON could not carry put back. `marker` is what
 * stands for what was removed, and `renamed` answers what the name of a field became, where it
 * changed: an engine's answer says only the new name.
 */
export function restored(
    given: Held,
    out: unknown,
    marker: string,
    renamed: (name: string) => string,
): unknown {
    switch (given.as) {
        case 'text':
            // Unchanged, it is what was given, halves of characters and all.
            return out === given.sent ? given.text : out;
        case 'marker':
            return marker;
        case 'kept':
            return typeof out === 'string' ? out : given.value;
        case 'list':
            return Array.isArray(out)
                ? given.items.map((item, index) => restored(item, out[index], marker, renamed))
                : out;
        case 'fields':
            return typeof out === 'object' && out !== null
                ? fields(given.fields, out as Record<string, unknown>, marker, renamed)
                : out;
    }
}

/**
 * The fields of an object in the order of the names they were given under. A name an engine left
 * as it was is in its answer, and keeps how it was written; one it changed is not, and is asked
 * for.
 */
function fields(
    given: readonly (readonly [string, Held])[],
    out: Record<string, unknown>,
    marker: string,
    renamed: (name: string) => string,
): object {
    const answered = given.map(([name, inner]) => {
        const sent = whole(name);
        const shown = Object.hasOwn(out, sent) ? sent : renamed(sent);
        const value = restored(inner, out[shown], marker, renamed);
        return [shown === sent ? name : shown, value] as const;
    });
    return Object.fromEntries(answered);
}

/** `text` with each half of a character that has no other half written as U+FFFD, as UTF-8 does. */
export function whole(text: string): string {
    return text.replace(
        /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/g,
        '�',
    );
}
