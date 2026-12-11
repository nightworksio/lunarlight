// Changing what a JSON document says, and not one byte around it.
//
// A document that is parsed and written again has other spaces, other numbers and no member twice.
// So it is changed as text: each value is found where it stands, and what is not changed is copied.
import { trimmedWhite, trimmedWhiteEnd, trimmedWhiteStart } from '@nightworksio/lunarlight-bytes';

import { carries } from './credentials.ts';
import { REDACTED, alone } from './marker.ts';
import { parsed } from './parse.ts';
import { sameName } from './text.ts';

/** What is written in place of what a document says. */
export interface Rewrite {
    /** What `text` becomes: a string, without its quotes and its escapes, the name of a member, or a whole number. */
    text(text: string): string;
    /** Whether the value `raw` goes whole, being the one of the member `name`. */
    takes(name: string, raw: string): boolean;
    /**
     * Whether `name`, standing beside a value in an object of its own, says that it is a
     * credential: `{"name": "Authorization", "value": "…"}`.
     */
    announces(name: string): boolean;
}

/** The members that name what the member `value` beside them is. */
export const NAMING: readonly string[] = ['name', 'key', 'header'];

/** The members that hold what is named beside them. */
export const NAMED: readonly string[] = ['value', 'values'];

/** A number as JSON writes one, with the spaces it allows around it. */
const NUMBER = /^[ \t\n\r]*-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?[ \t\n\r]*$/u;

/** `text` as `by` rewrites it, or nothing where it is no JSON document: an object or a list. */
export function rewritten(text: string, by: Rewrite): string | undefined {
    const start = trimmedWhiteStart(text);
    if (!start.startsWith('{') && !start.startsWith('[')) {
        return undefined;
    }
    return parsed(text) === undefined ? undefined : value(text, by);
}

function value(raw: string, by: Rewrite): string {
    const core = trimmedWhite(raw);
    const inner = core.slice(1, -1);
    const within = (open: string, close: string) =>
        core.length >= 2 && core.startsWith(open) && core.endsWith(close);
    let written: string;
    if (within('{', '}')) {
        written = `{${members(inner, by)}}`;
    } else if (within('[', ']')) {
        written = `[${items(inner, by)}]`;
    } else {
        const text = string(core);
        if (text !== undefined) {
            written = changed(core, text, by.text(text));
        } else if (/^\d*$/u.test(core)) {
            written = changed(core, core, by.text(core));
        } else {
            written = core;
        }
    }
    return inPlace(raw, written);
}

/** `raw`, which says `text`, or `next` where that is something else. */
function changed(raw: string, text: string, next: string): string {
    if (next === text) {
        return raw;
    }
    return raw === text && NUMBER.test(next) && Number.isFinite(Number(next))
        ? next
        : JSON.stringify(next);
}

/** `written` with the space that is around `raw`. */
function inPlace(raw: string, written: string): string {
    const before = raw.length - trimmedWhiteStart(raw).length;
    const after = Math.max(trimmedWhiteEnd(raw).length, before);
    return raw.slice(0, before) + written + raw.slice(after);
}

/** A marker in place of `raw`, or `raw` where it is one. */
function taken(raw: string): string {
    const text = string(trimmedWhite(raw));
    return text !== undefined && alone(text) ? raw : inPlace(raw, JSON.stringify(REDACTED));
}

/** The text of a string, or nothing where `core` is none. */
function string(core: string): string | undefined {
    const value = parsed(trimmedWhite(core))?.value;
    return typeof value === 'string' ? value : undefined;
}

function isOneOf(name: string, of: readonly string[]): boolean {
    return of.some((one) => sameName(name, one));
}

function members(inner: string, by: Rewrite): string {
    const found: [raw: string, name: string, held: string][] = [];
    for (const member of apart(inner, ',')) {
        const [raw = ''] = apart(member, ':');
        const name = string(raw);
        if (member.charAt(raw.length) === ':' && name !== undefined) {
            found.push([raw, name, member.slice(raw.length + 1)]);
        }
    }
    if (found.length === 0) {
        return inner;
    }
    const announced = found.some(([, name, held]) => {
        const said = isOneOf(name, NAMING) ? string(held) : undefined;
        return said !== undefined && by.announces(said);
    });
    return found
        .map(([raw, name, held]) => {
            const takes = (announced && isOneOf(name, NAMED)) || by.takes(name, held);
            const written = takes ? taken(held) : value(held, by);
            return `${inPlace(raw, changed(trimmedWhite(raw), name, by.text(name)))}:${written}`;
        })
        .join(',');
}

/** The items of a list. A list of two may be a header and its value. */
function items(inner: string, by: Rewrite): string {
    const all = apart(inner, ',');
    if (all.length === 2) {
        const [name = '', held = ''] = all;
        const header = string(name);
        if (header !== undefined && carries(header) && string(held) !== undefined) {
            return `${name},${taken(held)}`;
        }
    }
    return all.map((item) => value(item, by)).join(',');
}

/** `inner` cut at each `at` that is in no string, list or object within it. */
function apart(inner: string, at: string): string[] {
    let quoted = false;
    let escaped = false;
    let depth = 0;
    const parts: string[] = [];
    let from = 0;
    for (let index = 0; index < inner.length; index += 1) {
        const character = inner.charAt(index);
        if (!quoted && depth === 0 && character === at) {
            parts.push(inner.slice(from, index));
            from = index + 1;
        }
        if (!quoted && (character === '{' || character === '[')) {
            depth += 1;
        } else if (!quoted && (character === '}' || character === ']')) {
            depth = Math.max(depth - 1, 0);
        } else {
            quoted = quoted !== (character === '"' && !escaped);
        }
        escaped = quoted && character === '\\' && !escaped;
    }
    parts.push(inner.slice(from));
    return parts;
}
