// A value of JavaScript as the module reads it, which is JSON, and back.
//
// The package's own engine reads a value as `JSON.stringify` would, with a few answers of its own:
// bytes, what leads back to itself and what is more than a thousand deep become the marker, and what
// JSON has no way to write is left as it is. The module reads JSON alone, so what JavaScript means is
// settled here, the way the package's own engine settles it, and what the module answers is put back
// together with what JSON could not carry.

import { DEEPEST } from './engine.ts';

/** A part of a value as it was given, beside what is handed to the module for it. */
export type Held =
    /** A string, handed over without the halves of characters JSON cannot write. */
    | { readonly as: 'text'; readonly text: string; readonly sent: string }
    /** A value that stays what it is, unless it is under a key. */
    | { readonly as: 'kept'; readonly value: unknown; readonly sent: unknown }
    /** Bytes, what leads back to itself, and what is too deep: the marker, wherever it is. */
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
 */
const OPAQUE = Object.freeze({});

/** `value`, held, as `JSON.stringify` names it under `key`. */
export function held(value: unknown): Held {
    return part(value, 0, '', new Set());
}

function part(value: unknown, depth: number, key: string, within: Set<object>): Held {
    if (typeof value === 'string') {
        return { as: 'text', text: value, sent: whole(value) };
    }
    if (typeof value !== 'object' || value === null) {
        return { as: 'kept', value, sent: standIn(value) };
    }
    if (ArrayBuffer.isView(value) || depth > DEEPEST || within.has(value)) {
        return { as: 'marker', sent: OPAQUE };
    }
    within.add(value);
    const inside = parts(value, depth + 1, key, within);
    within.delete(value);
    return inside;
}

function parts(value: object, depth: number, key: string, within: Set<object>): Held {
    if ('toJSON' in value && typeof value.toJSON === 'function') {
        return part(Reflect.apply(value.toJSON, value, [key]), depth, key, within);
    }
    if (Array.isArray(value)) {
        // `map` passes over a hole, as the package's own engine does, and JSON writes one as null.
        const items = value.map((item: unknown, index) => part(item, depth, String(index), within));
        const holes: readonly (Held | undefined)[] = items;
        return { as: 'list', items, sent: Array.from(holes, (item) => item?.sent ?? null) };
    }
    const fields = Object.entries(value).map(
        ([name, inner]) => [name, part(inner, depth, name, within)] as const,
    );
    // Not by assigning each, which would make `__proto__` something else than a name.
    const sent = Object.fromEntries(fields.map(([name, inner]) => [whole(name), inner.sent]));
    return { as: 'fields', fields, sent };
}

/**
 * What the module is handed for a value that is no string, list or object. Under a key a number is
 * judged by whether it is a count, which is to say not below zero, and everything else by how it is
 * written: `true`, `false` and `null` the same in JSON, and the rest as no count, result or path.
 */
function standIn(value: unknown): unknown {
    switch (typeof value) {
        case 'number':
            return Number.isFinite(value) ? value : value > 0 ? 1 : -1;
        case 'bigint':
            return value >= 0n ? 1 : -1;
        case 'boolean':
            return value;
        default:
            return value === null ? null : OPAQUE;
    }
}

/**
 * The module's answer `out` for `given`, with what JSON could not carry put back. `marker` is what
 * stands for what was removed, and `renamed` answers what the name of a field became, where it
 * changed: the module's answer says only the new name.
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
 * The fields of an object in the order of the names they were given under, as the package's own
 * engine writes them. A name the module left as it was is in its answer, and keeps how it was
 * written; one it changed is not, and is asked for.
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
